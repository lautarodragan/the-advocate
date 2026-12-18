//! The panoramas each map is asked for by the pages that jump to it.
//!
//! A page that `Teleport`s to another map goes on there, so a `ChangePBG`
//! after the jump changes the destination's panorama: Ib's doors jump to a
//! room and then say which of its pictures it has by now, and The Frozen
//! World's encounters jump to the battle's map and then name the place's
//! backdrop. Wally converts one map at a time and reads the pictures its own
//! pages name; these are the others, which the converter gathers over the
//! cartridge's maps and hands over with the map's request. The event
//! compiler numbers them in the destination's list: see `CHANGE_PBG` in
//! rm2k-snes-events.
//!
//! Only where the page is on that map for certain, by the same [`Followed`]
//! the compiler asks. Not a parallel page's, which does not go on on the other
//! side, nor a common event's, whose shared body knows no map.

use crate::compiler::commands as theirs;
use crate::game::{Command, GameMap};
use rm2k_rules::picture::Up;
use rm2k_rules::whereabouts::{Place, UpByMap};
use rm2k_snes_events::codes::{
    CALL_EVENT, CHANGE_PBG, RECALL_TO_LOCATION, TELEPORT, TRIGGER_PARALLEL,
};
use rm2k_snes_events::game::Command as Compiled;
use rm2k_snes_events::landings::{Followed, Start};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use wally::request::LandedPanorama;

/// By destination, each `ChangePBG` once, in the order of the maps, their
/// events and their pages; and then the test pages', `cases`, each with the
/// map it runs on.
pub fn panoramas(
    maps: &[&GameMap],
    cases: &[(i32, Vec<Command>)],
    commons: &BTreeMap<i32, Vec<Command>>,
) -> BTreeMap<i32, Vec<LandedPanorama>> {
    let mut out: BTreeMap<i32, Vec<LandedPanorama>> = BTreeMap::new();
    let bodies = Bodies::of(maps, commons);
    let pages = maps.iter().flat_map(|m| {
        let pages = m.events.iter().flat_map(|e| &e.pages);
        pages
            .filter(|p| p.trigger != TRIGGER_PARALLEL)
            .map(|p| (m.id, &p.commands))
    });
    for (on, commands) in pages.chain(cases.iter().map(|(m, c)| (*m, c))) {
        for (to, asked) in after_jumps(on, commands, &bodies) {
            let list = out.entry(to).or_default();
            if !list.contains(&asked) {
                list.push(asked);
            }
        }
    }
    out
}

/// What a page may call, as [`Followed`] reads it: where a call leads is
/// where the page goes on.
#[derive(Default)]
struct Bodies {
    maps: BTreeSet<i32>,
    commons: BTreeMap<i32, Vec<Compiled>>,
    /// By map, event and page, from 1.
    pages: HashMap<(i32, i32, i32), Vec<Compiled>>,
}

impl Bodies {
    fn of(maps: &[&GameMap], commons: &BTreeMap<i32, Vec<Command>>) -> Bodies {
        let mut pages = HashMap::new();
        for m in maps {
            for e in &m.events {
                for (page, p) in (1..).zip(&e.pages) {
                    pages.insert((m.id, e.id, page), theirs(&p.commands));
                }
            }
        }
        Bodies {
            maps: maps.iter().map(|m| m.id).collect(),
            commons: commons.iter().map(|(&n, c)| (n, theirs(c))).collect(),
            pages,
        }
    }
}

/// What a page of map `own` asks for after its jumps, with the map each
/// takes it to. A jump to a map that is not one of the cartridge's is a
/// message, and the page stays where it was.
fn after_jumps(own: i32, commands: &[Command], bodies: &Bodies) -> Vec<(i32, LandedPanorama)> {
    let mut out = Vec::new();
    let has = |codes: &[i32]| commands.iter().any(|c| codes.contains(&c.code));
    if !has(&[CHANGE_PBG]) || !has(&[TELEPORT, RECALL_TO_LOCATION, CALL_EVENT]) {
        return out;
    }
    let commands = theirs(commands);
    let start = Start {
        map: Some(own),
        jumped: false,
        sure: true,
    };
    let followed = Followed::of(
        &commands,
        start,
        &|n| Some(&bodies.commons.get(&n)?[..]),
        &|map, event, page| Some(&bodies.pages.get(&(map, event, page))?[..]),
        &|map| i32::try_from(map).is_ok_and(|m| bodies.maps.contains(&m)),
        &BTreeSet::new(),
    );
    let mut up = UpByMap::new(Up::default());
    for (i, c) in commands.iter().enumerate() {
        let p = &c.parameters;
        up.passes(&followed.places, i, c.line(), &c.string, p);
        let (Place::Other(to), true) = followed.places.at(i) else {
            continue;
        };
        if c.code != CHANGE_PBG || c.string.is_empty() {
            continue;
        }
        let axis = |k: usize| p.get(k).is_some_and(|&v| v != 0);
        let (erased, shown) = up.up(Place::Other(to)).done();
        let asked = LandedPanorama {
            name: c.string.clone(),
            loops: (axis(0), axis(1)),
            erased,
            shown,
        };
        out.push((to, asked));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rm2k_snes_events::codes::{COND_BRANCH, COND_ELSE, COND_END};

    fn c(code: i32, indent: i32, parameters: &[i32], string: &str) -> Command {
        Command {
            code,
            indent,
            string: string.to_string(),
            parameters: parameters.to_vec(),
        }
    }

    /// Maps 1, 5 and 7, and common event 3, which jumps to 5.
    fn bodies() -> Bodies {
        Bodies {
            maps: BTreeSet::from([1, 5, 7]),
            commons: BTreeMap::from([(3, theirs(&[c(TELEPORT, 0, &[5, 1, 1], "")]))]),
            ..Bodies::default()
        }
    }

    fn asked(commands: &[Command]) -> Vec<(i32, String)> {
        after_jumps(1, commands, &bodies())
            .into_iter()
            .map(|(to, l)| (to, l.name))
            .collect()
    }

    /// Ib's door: one branch jumps and changes the picture, and the other
    /// changes its own map's. And a change that some way reaches without the
    /// jump is nobody's.
    #[test]
    fn a_change_is_the_map_s_the_page_is_on_for_certain() {
        let jump = |indent, to| c(TELEPORT, indent, &[to, 1, 1], "");
        let pbg = |indent, name| c(CHANGE_PBG, indent, &[0; 6], name);
        let when = |indent| c(COND_BRANCH, indent, &[], "");
        let or_else = |indent| c(COND_ELSE, indent, &[], "");
        let end = |indent| c(COND_END, indent, &[], "");
        assert_eq!(
            asked(&[
                pbg(0, "own"),
                when(0),
                jump(1, 5),
                pbg(1, "night"),
                when(1),
                pbg(2, "dusk"),
                end(1),
                or_else(0),
                pbg(1, "own"),
                end(0),
                pbg(0, "nobody's"),
            ]),
            ["night", "dusk"].map(|n| (5, n.to_string()))
        );
        // Both of its branches jump, or what it calls does.
        let both = [when(0), jump(1, 5), or_else(0), jump(1, 5), end(0)];
        let call = c(CALL_EVENT, 0, &[0, 3, 0], "");
        for jumps in [&both[..], &[call]] {
            let page = [jumps, &[pbg(0, "dawn")]].concat();
            assert_eq!(asked(&page), [(5, "dawn".to_string())]);
        }
        // To a map the cartridge does not carry, and to its own: no jump.
        assert!(asked(&[jump(0, 9), pbg(0, "a"), jump(0, 1), pbg(0, "b")]).is_empty());
        // Wherever a recall goes.
        assert!(asked(&[
            jump(0, 5),
            c(RECALL_TO_LOCATION, 0, &[1, 2, 3], ""),
            pbg(0, "a")
        ])
        .is_empty());
    }

    /// What the page did to the pictures goes with it, and only since the
    /// jump: before it they were another map's.
    #[test]
    fn a_change_takes_the_pictures_since_the_jump() {
        let show = |number, name| c(11110, 0, &[number], name);
        let commands = [
            show(1, "Before"),
            c(TELEPORT, 0, &[5, 1, 1], ""),
            show(2, "Lamp"),
            c(11130, 0, &[3], ""),
            c(CHANGE_PBG, 0, &[0; 6], "night"),
        ];
        let asked = after_jumps(1, &commands, &bodies());
        let [(5, night)] = &asked[..] else {
            panic!("{asked:?}");
        };
        assert_eq!(night.erased, BTreeSet::from([3]));
        assert_eq!(night.shown, BTreeMap::from([(2, "lamp".to_string())]));
    }
}
