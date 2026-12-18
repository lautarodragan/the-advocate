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
//! Only where the page is on that map for certain, by the same [`Landed`] the
//! compiler asks. Not a parallel page's, which does not go on on the other
//! side, nor a common event's, whose shared body knows no map.

use crate::game::{Command, GameMap};
use rm2k_rules::picture::Up;
use rm2k_snes_events::codes::{CHANGE_PBG, RECALL_TO_LOCATION, TELEPORT, TRIGGER_PARALLEL};
use rm2k_snes_events::pages::Landed;
use std::collections::{BTreeMap, BTreeSet};
use wally::request::LandedPanorama;

/// By destination, each `ChangePBG` once, in the order of the maps, their
/// events and their pages; and then the test pages', `cases`, each with the
/// map it runs on.
pub fn panoramas(
    maps: &[&GameMap],
    cases: &[(i32, Vec<Command>)],
) -> BTreeMap<i32, Vec<LandedPanorama>> {
    let ids: BTreeSet<i32> = maps.iter().map(|m| m.id).collect();
    let mut out: BTreeMap<i32, Vec<LandedPanorama>> = BTreeMap::new();
    let pages = maps.iter().flat_map(|m| {
        let pages = m.events.iter().flat_map(|e| &e.pages);
        pages
            .filter(|p| p.trigger != TRIGGER_PARALLEL)
            .map(|p| (m.id, &p.commands))
    });
    for (on, commands) in pages.chain(cases.iter().map(|(m, c)| (*m, c))) {
        for (to, asked) in after_jumps(on, commands, &ids) {
            let list = out.entry(to).or_default();
            if !list.contains(&asked) {
                list.push(asked);
            }
        }
    }
    out
}

/// What a page of map `own` asks for after its jumps, with the map each
/// takes it to. A jump to a map that is not one of `maps`, the cartridge's,
/// is a message, and the page stays where it was.
fn after_jumps(own: i32, commands: &[Command], maps: &BTreeSet<i32>) -> Vec<(i32, LandedPanorama)> {
    let mut out = Vec::new();
    // `None` after a `RecallToLocation`: which map is its variables' to say.
    let mut on = Some(own);
    let mut jumped = false;
    let mut landed = Landed::default();
    let mut up = Up::default();
    for c in commands {
        landed.passes(c.code, c.indent);
        up.passes(c.code, c.indent, &c.string, &c.parameters);
        let p = &c.parameters;
        match c.code {
            TELEPORT => {
                // To its own map without having left it, no jump; to the one
                // a branch before jumped to, one again.
                let stays = |to: i32| to == own && !jumped;
                if let Some(&to) = p.first().filter(|&&to| !stays(to) && maps.contains(&to)) {
                    on = Some(to);
                    jumped = true;
                    landed = Landed::at(c.indent);
                    up = Up::default();
                }
            }
            RECALL_TO_LOCATION => {
                on = None;
                jumped = true;
            }
            CHANGE_PBG if landed.certain() && !c.string.is_empty() => {
                let axis = |k: usize| p.get(k).is_some_and(|&v| v != 0);
                if let Some(to) = on {
                    let (erased, shown) = up.done();
                    let asked = LandedPanorama {
                        name: c.string.clone(),
                        loops: (axis(0), axis(1)),
                        erased,
                        shown,
                    };
                    out.push((to, asked));
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(code: i32, indent: i32, parameters: &[i32], string: &str) -> Command {
        Command {
            code,
            indent,
            string: string.to_string(),
            parameters: parameters.to_vec(),
        }
    }

    fn asked(commands: &[Command]) -> Vec<(i32, String)> {
        after_jumps(1, commands, &BTreeSet::from([1, 5, 7]))
            .into_iter()
            .map(|(to, l)| (to, l.name))
            .collect()
    }

    /// Ib's door: one branch jumps and changes the picture, the other only
    /// jumps. And a change that some way reaches without the jump is nobody's.
    #[test]
    fn a_change_is_the_map_s_the_page_is_on_for_certain() {
        let jump = |indent, to| c(TELEPORT, indent, &[to, 1, 1], "");
        let pbg = |indent, name| c(CHANGE_PBG, indent, &[0; 6], name);
        let other = |indent| c(0, indent, &[], "");
        assert_eq!(
            asked(&[
                pbg(0, "own"),
                other(0),
                jump(1, 5),
                pbg(1, "night"),
                other(2),
                pbg(2, "dusk"),
                other(0),
                jump(1, 5),
                pbg(1, "dawn"),
                other(0),
                pbg(0, "nobody's"),
            ]),
            ["night", "dusk", "dawn"].map(|n| (5, n.to_string()))
        );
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
        let asked = after_jumps(1, &commands, &BTreeSet::from([1, 5]));
        let [(5, night)] = &asked[..] else {
            panic!("{asked:?}");
        };
        assert_eq!(night.erased, BTreeSet::from([3]));
        assert_eq!(night.shown, BTreeMap::from([(2, "lamp".to_string())]));
    }
}
