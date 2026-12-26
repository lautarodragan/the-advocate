//! **A map drawn once for each side of a switch**: `[[maps.by_switch]]` in
//! the project file.
//!
//! A game's towns can have hundreds of still events with a page for the day
//! and another under the night's switch. None of them is a single drawing, so
//! none is painted into the map —`decorative_events` and `baked_events` ask
//! for that—, and as sprites they do not fit; and the night's ChipSet and
//! panorama, which a page of the map swaps in as it loads, are a second map in
//! all but its cells. If the switch never changes with the map up, whoever
//! enters it knows which of the two it is: so the cartridge carries both, the
//! map with the switch off, in its place, and with it on, with a number of its
//! own, and each `Teleport` to it asks the switch. Each is a map like any
//! other for every stage: its events drawn into it, its colours, its depth and
//! its layout are its own.
//!
//! It is done **to the dump**, before anything reads it, and so nothing else
//! knows of it but the table of RM2k ids, where both are the same map:
//!
//! * a page that asks for the switch loses the condition where it holds, and
//!   goes where it does not; a page under one without conditions, which RM2k
//!   never picks, goes too. An event left with no page goes, unless somebody
//!   names it;
//! * the branch of a `ConditionalBranch` on it that is not taken is emptied;
//! * the ChipSet and the panorama a page that runs by itself puts up before
//!   anything that takes time are the map's own;
//! * a `Teleport` to it, in the other maps and in the common events, becomes a
//!   branch on the switch with one to each; in one of the maps by the same
//!   switch, the one of its side.
//!
//! **Which switch and which maps are the project's to say**, since each map
//! costs the cartridge a second one. What is checked is what it takes for it to
//! be right, and a project whose game does otherwise is told where: that
//! nothing changes the switch with the map up, and that no page goes on after a
//! jump to it with what names what a map has —see [`Refused`]—.
//!
//! What it does not do: a `RecallToLocation` to a place memorized on the map
//! goes to its side with the switch off, which is said if the game has one.

use crate::fail::Result;
use crate::game::Command;
use crate::paths::next_of;
use crate::trim;
use ditto::dump::Dump;
use ditto::schema::{self, EventCommand, EventCommandCode, EventPage};
use rm2k_project::Project;
use rm2k_rules::reach::{
    page_switches_off, page_switches_on, route_switches_off, route_switches_on,
};
use rm2k_snes_audio::cartridge::{Key, Songs};
use rm2k_snes_events::codes::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// A `ConditionalBranch` that asks for a switch, and that it is on.
const BRANCH_SWITCH: i32 = 0;
const BRANCH_ON: i32 = 0;
/// `ControlSwitches` that names its switches: one, or a range.
const SWITCHES_ONE: i32 = 0;
const SWITCHES_RANGE: i32 = 1;

/// The project's: each map, and the switch it is by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked(pub BTreeMap<i32, i32>);

impl Asked {
    pub fn read(project: &Project) -> Result<Asked> {
        let mut out = BTreeMap::new();
        let key = "[[maps.by_switch]]";
        for entry in project.list_or_empty(&["maps", "by_switch"])? {
            let Some(entry) = entry.as_table() else {
                crate::stop!("{key}: each one is a table, `switch = …` and `maps = [ … ]`");
            };
            if let Some(other) = entry
                .keys()
                .find(|k| !["switch", "maps"].contains(&k.as_str()))
            {
                crate::stop!("{key}: `{other}` is not one of its keys, `switch` and `maps`");
            }
            let number = |v: &toml::Value| v.as_integer().and_then(|n| i32::try_from(n).ok());
            let Some(switch) = entry.get("switch").and_then(number) else {
                crate::stop!("{key}: it has to say which `switch`, a number");
            };
            let maps = entry.get("maps").and_then(|v| v.as_array());
            let maps: Option<Vec<i32>> = maps.and_then(|m| m.iter().map(number).collect());
            let Some(maps) = maps else {
                crate::stop!(
                    "{key}, switch {switch}: it has to say which `maps`, a list of numbers"
                );
            };
            for map in maps {
                if out.insert(map, switch).is_some() {
                    crate::stop!("{key}: map {map} is in it twice, and a map goes by one switch");
                }
            }
        }
        Ok(Asked(out))
    }
}

/// What a map with the switch on is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Side {
    /// The map it is, by its RM2k id.
    pub of: i32,
    pub switch: i32,
}

/// The dump with the maps of [`Asked`] on both sides.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sides {
    pub dump: PathBuf,
    /// The maps with their switch on, by the number each has in this dump.
    pub on: BTreeMap<i32, Side>,
    /// What there is to say in the log.
    pub says: Vec<String>,
}

impl Sides {
    /// `maps`, each of those followed by its other side.
    pub fn with_both(&self, maps: &[i32]) -> Vec<i32> {
        let side = |map: i32| self.on.iter().filter(move |(_, s)| s.of == map);
        let both = |&map: &i32| std::iter::once(map).chain(side(map).map(|(&id, _)| id));
        maps.iter().flat_map(both).collect()
    }

    /// Gives a map's two sides the same music and sounds, in `songs`, by the
    /// maps' places in `table`: what either asks for. They ask for nearly the
    /// same, and two packages a sound apart are two of everything that is told
    /// apart by package —the pitches of the `.msu`'s sound effects have a bank,
    /// and Unterwegs in Düsterburg's seven towns passed it—.
    pub fn one_package(&self, table: &[i32], songs: &mut Songs) {
        fn both<V: Clone + PartialEq>(all: &mut HashMap<Key, Vec<V>>, a: Key, b: Key) {
            let mut union = all.get(&a).cloned().unwrap_or_default();
            for v in all.get(&b).cloned().unwrap_or_default() {
                if !union.contains(&v) {
                    union.push(v);
                }
            }
            if !union.is_empty() {
                all.insert(a, union.clone());
                all.insert(b, union);
            }
        }
        fn add<V: Clone + PartialEq>(to: &mut Vec<V>, from: &[V]) {
            for v in from {
                if !to.contains(v) {
                    to.push(v.clone());
                }
            }
        }
        let place = |map: i32| table.iter().position(|&m| m == map).map(Key::Map);
        for (&id, side) in &self.on {
            let (Some(a), Some(b)) = (place(side.of), place(id)) else {
                continue;
            };
            let mut union = songs.per_package.get(&a).cloned().unwrap_or_default();
            let other = songs.per_package.get(&b).cloned().unwrap_or_default();
            add(&mut union.songs, &other.songs);
            add(&mut union.sounds, &other.sounds);
            add(&mut union.destinations, &other.destinations);
            songs.per_package.insert(a, union.clone());
            songs.per_package.insert(b, union);
            both(&mut songs.exits, a, b);
            both(&mut songs.jumps, a, b);
        }
    }

    /// [`Sides::with_both`], for what the project says of some maps.
    pub fn both(&self, maps: BTreeSet<i32>) -> BTreeSet<i32> {
        let maps: Vec<i32> = maps.into_iter().collect();
        self.with_both(&maps).into_iter().collect()
    }
}

/// Whether `c` can change `switch`: a `ControlSwitches` of it, or of any that
/// a variable says, or a `MoveEvent`'s route.
fn changes((code, p): (i32, &[i32]), switch: i32) -> bool {
    match (code, p) {
        (CONTROL_SWITCHES, &[SWITCHES_ONE, one, ..]) => one == switch,
        (CONTROL_SWITCHES, &[SWITCHES_RANGE, first, last, ..]) => (first..=last).contains(&switch),
        (CONTROL_SWITCHES, _) => true,
        (MOVE_EVENT, _) => {
            route_switches_on(p).contains(&switch) || route_switches_off(p).contains(&switch)
        }
        _ => false,
    }
}

fn line(c: &EventCommand) -> (i32, &[i32]) {
    (c.code.to_i32(), &c.parameters)
}

/// Whether page `p` can change `switch`, with its commands or its own route.
fn page_changes(p: &EventPage, switch: i32) -> bool {
    p.event_commands.iter().any(|c| changes(line(c), switch))
        || page_switches_on(p).contains(&switch)
        || page_switches_off(p).contains(&switch)
}

/// The rest of the database that can turn a switch on.
struct Others {
    commons: Vec<schema::CommonEvent>,
    items: Vec<schema::Item>,
    skills: Vec<schema::Skill>,
}

/// The commands `commands` can go on with once a `Teleport` of theirs has
/// taken the hero to `map`, up to the next that takes him elsewhere.
fn after_a_jump(commands: &[EventCommand], map: i32) -> Vec<&EventCommand> {
    let is = |c: &EventCommand, code: i32| c.code.to_i32() == code;
    let to_it = |c: &EventCommand| is(c, TELEPORT) && c.parameters.first() == Some(&map);
    if !commands.iter().any(to_it) {
        return Vec::new();
    }
    let ours: Vec<Command> = commands.iter().map(Command::from_dump).collect();
    let next = next_of(&ours);
    let jumps = (0..commands.len()).filter(|&i| to_it(&commands[i]));
    let mut left: Vec<usize> = jumps.flat_map(|i| next[i].clone()).collect();
    let mut seen = BTreeSet::new();
    while let Some(i) = left.pop() {
        let Some(c) = commands.get(i) else { continue };
        if is(c, TELEPORT) || is(c, RECALL_TO_LOCATION) || !seen.insert(i) {
            continue;
        }
        left.extend(&next[i]);
    }
    seen.into_iter().map(|i| &commands[i]).collect()
}

/// Why map `map`, whose pages are `events`, cannot go by `switch`: what
/// changes it with the map up, or what goes on after a jump to it with
/// something of the map's own tables, which its two sides number apart.
fn refused(
    map: i32,
    switch: i32,
    maps: &BTreeMap<i32, Vec<schema::Event>>,
    others: &Others,
) -> Option<String> {
    let pages = |id: i32| {
        let events = maps.get(&id).into_iter().flatten();
        events.flat_map(|e| e.pages.iter().map(move |p| (e, p)))
    };
    let place = |id: i32, e: &schema::Event, p: &EventPage| {
        format!(
            "event {} at ({}, {}) of map {id}, page {}",
            e.id, e.x, e.y, p.id
        )
    };
    if let Some((e, p)) = pages(map).find(|(_, p)| page_changes(p, switch)) {
        return Some(format!("{} changes it, with the map up", place(map, e, p)));
    }
    // Whoever runs them: a common event can be called from anywhere.
    let mut commons = others.commons.iter();
    if let Some(c) = commons.find(|c| c.event_commands.iter().any(|c| changes(line(c), switch))) {
        return Some(format!(
            "common event {} changes it, and can run on any map",
            c.id
        ));
    }
    let item = |i: &&schema::Item| i.r#type == schema::ItemType::Switch && i.switch_id == switch;
    if let Some(i) = others.items.iter().find(item) {
        return Some(format!("item {} turns it on, on any map", i.id));
    }
    let skill = |s: &&schema::Skill| s.r#type == schema::SkillType::Switch && s.switch_id == switch;
    if let Some(s) = others.skills.iter().find(skill) {
        return Some(format!("skill {} turns it on, on any map", s.id));
    }
    for &id in maps.keys() {
        for (e, p) in pages(id) {
            for c in after_a_jump(&p.event_commands, map) {
                let why = match line(c) {
                    c if changes(c, switch) => {
                        "changes the switch after, with the map up".to_string()
                    }
                    (code @ (SHOW_PICTURE | CHANGE_PBG), _) => format!(
                        "goes on with a {}, which is numbered in the map's own tables, and those of its two sides are \
                         not the same",
                        if code == SHOW_PICTURE { "ShowPicture" } else { "ChangePBG" }
                    ),
                    _ => continue,
                };
                return Some(format!("{} jumps to it and {why}", place(id, e, p)));
            }
        }
    }
    None
}

/// `commands` with every branch on `switch` emptied that is not taken with it
/// `on`. One with a `Label` in it stays: something outside may jump there.
fn folded(commands: &[EventCommand], switch: i32, on: bool) -> Vec<EventCommand> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(c) = commands.get(i) {
        out.push(c.clone());
        i += 1;
        let (COND_BRANCH, &[BRANCH_SWITCH, asked, how, ..]) = line(c) else {
            continue;
        };
        if asked != switch {
            continue;
        }
        let mut taken = (how == BRANCH_ON) == on;
        let indent = c.indent;
        loop {
            let ends = |c: &EventCommand| {
                c.indent <= indent && matches!(c.code.to_i32(), COND_ELSE | COND_END)
            };
            let len = commands[i..].iter().position(ends);
            let arm = &commands[i..i + len.unwrap_or(commands.len() - i)];
            if taken {
                out.extend(folded(arm, switch, on));
            } else if arm.iter().any(|c| c.code.to_i32() == LABEL) {
                out.extend_from_slice(arm);
            } else {
                // The `END` that closes it.
                out.extend(arm.last().filter(|c| c.code.to_i32() == END).cloned());
            }
            i += arm.len();
            match commands.get(i) {
                Some(c) if c.code.to_i32() == COND_ELSE => {
                    out.push(c.clone());
                    i += 1;
                    taken = !taken;
                }
                _ => break,
            }
        }
    }
    out
}

/// Whether `p` has no condition left.
fn always(p: &EventPage) -> bool {
    p.condition.flags == schema::EventPageConditionFlags::default()
}

/// `events` with `switch` always `on`. `named` are the ones somebody names,
/// and `called`, whether a page of one may be called by its number.
fn side(
    events: &[schema::Event],
    switch: i32,
    on: bool,
    named: &BTreeSet<i32>,
    called: &dyn Fn(&schema::Event) -> bool,
) -> Vec<schema::Event> {
    let mut out = Vec::new();
    for e in events {
        let mut e = e.clone();
        for p in &mut e.pages {
            p.event_commands = folded(&p.event_commands, switch, on);
        }
        if called(&e) {
            out.push(e);
            continue;
        }
        let mut pages = Vec::new();
        for p in &e.pages {
            let mut p = p.clone();
            let c = &mut p.condition;
            let a = c.flags.switch_a && c.switch_a_id == switch;
            let b = c.flags.switch_b && c.switch_b_id == switch;
            if (a || b) && !on {
                continue;
            }
            c.flags.switch_a &= !a;
            c.flags.switch_b &= !b;
            pages.push(p);
        }
        pages.sort_by_key(|p| p.id);
        if let Some(last) = pages.iter().rposition(always) {
            pages.drain(..last);
        }
        if pages.is_empty() && !named.contains(&e.id) {
            continue;
        }
        if !pages.is_empty() {
            e.pages = pages;
        }
        out.push(e);
    }
    out
}

/// What the map shows as it loads: the ChipSet and the panorama the pages
/// that run by themselves put up, before anything that takes time. Of the
/// branches on `switch` only the arm taken is left: see [`folded`].
///
/// A page above it that waits for something keeps it from running, and is not
/// asked about: it is how one runs once, turning on at its end the switch of an
/// empty page, and every way into the map turns it off.
fn as_it_loads(events: &[schema::Event], switch: i32) -> (Option<i32>, Option<EventCommand>) {
    let (mut chipset, mut panorama) = (None, None);
    for e in events {
        let Some(p) = e.pages.first().filter(|p| always(p)) else {
            continue;
        };
        if !matches!(p.trigger.to_i32(), TRIGGER_AUTOSTART | TRIGGER_PARALLEL) {
            continue;
        }
        // Past a branch somebody else decides, only what is outside it.
        let mut unsure: Option<i32> = None;
        for c in &p.event_commands {
            if let Some(indent) = unsure {
                if c.indent > indent || c.code.to_i32() == COND_ELSE {
                    continue;
                }
                unsure = None;
            }
            match c.code.to_i32() {
                CHANGE_MAP_TILESET => chipset = c.parameters.first().copied(),
                CHANGE_PBG => panorama = Some(c.clone()),
                COND_BRANCH => {
                    let ours = matches!(c.parameters[..], [BRANCH_SWITCH, s, ..] if s == switch);
                    unsure = Some(c.indent).filter(|_| !ours);
                }
                END
                | COND_ELSE
                | COND_END
                | CONTROL_SWITCHES
                | CONTROL_VARS
                | CHANGE_SPRITE_ASSOCIATION => {}
                _ => break,
            }
        }
    }
    (chipset, panorama)
}

/// The commands of `commands` with each `Teleport` to one of `sides`' maps
/// asking for its switch; one by the switch `known`, going to its side.
fn routed(
    commands: &[EventCommand],
    sides: &BTreeMap<i32, Side>,
    known: Option<(i32, bool)>,
) -> Vec<EventCommand> {
    let mut out = Vec::new();
    for c in commands {
        let to = c.parameters.first();
        let side = sides.iter().find(|(_, s)| to == Some(&s.of));
        let Some((&id, side)) = side.filter(|_| c.code.to_i32() == TELEPORT) else {
            out.push(c.clone());
            continue;
        };
        let mut there = c.clone();
        there.parameters[0] = id;
        match known {
            Some((switch, on)) if switch == side.switch => {
                out.push(if on { there } else { c.clone() });
            }
            _ => {
                let new = |code: i32, indent: i32, parameters: Vec<i32>| EventCommand {
                    code: EventCommandCode::from_i32(code),
                    indent,
                    parameters,
                    ..Default::default()
                };
                let deeper = |c: EventCommand| EventCommand {
                    indent: c.indent + 1,
                    ..c
                };
                let n = c.indent;
                let asks = vec![BRANCH_SWITCH, side.switch, BRANCH_ON, 0, 0, 1];
                out.push(new(COND_BRANCH, n, asks));
                out.push(deeper(there));
                out.push(new(END, n + 1, Vec::new()));
                out.push(new(COND_ELSE, n, Vec::new()));
                out.push(deeper(c.clone()));
                out.push(new(END, n + 1, Vec::new()));
                out.push(new(COND_END, n, Vec::new()));
            }
        }
    }
    out
}

fn jumps_to(commands: &[EventCommand], sides: &BTreeMap<i32, Side>) -> bool {
    let to = |c: &EventCommand| sides.values().any(|s| c.parameters.first() == Some(&s.of));
    let mut commands = commands.iter();
    commands.any(|c| c.code.to_i32() == TELEPORT && to(c))
}

fn events_of(map: &Value, id: i32) -> Result<Vec<schema::Event>> {
    let events = map
        .get("events")
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()));
    serde_json::from_value(events)
        .map_err(|e| crate::fail::Stop::new(format!("map {id}, its events: {e}")))
}

/// What the resolved view writes for `value`.
fn json(value: &impl serde::Serialize) -> Result<Value> {
    ditto::lcf::as_resolved(|| serde_json::to_value(value))
        .map_err(|e| crate::fail::Stop::new(format!("the maps by a switch: {e}")))
}

/// The map `map` on one side of `switch`, its events `events`: with what it
/// shows as it loads as its own.
fn sided(map: &Value, mut events: Vec<schema::Event>, switch: i32) -> Result<Value> {
    let mut out = map.clone();
    let (chipset, panorama) = as_it_loads(&events, switch);
    let mut set = |key: &str, value: Value| {
        out.as_object_mut()
            .map(|o| o.insert(key.to_string(), value));
    };
    if let Some(chipset) = chipset.filter(|&c| c != 0) {
        set("chipset_id", chipset.into());
    }
    if let Some(c) = &panorama {
        let p = |i: usize| c.parameters.get(i).copied().unwrap_or(0);
        set("parallax_flag", (!c.string.is_empty()).into());
        set("parallax_name", c.string.clone().into());
        set("parallax_loop_x", (p(0) != 0).into());
        set("parallax_loop_y", (p(1) != 0).into());
        set("parallax_auto_loop_x", (p(2) != 0).into());
        set("parallax_sx", p(3).into());
        set("parallax_auto_loop_y", (p(4) != 0).into());
        set("parallax_sy", p(5).into());
    }
    // Putting up again what is there does nothing, if nothing else puts up
    // another: without it the map does not count as one that swaps them.
    let commands = || {
        events
            .iter()
            .flat_map(|e| &e.pages)
            .flat_map(|p| &p.event_commands)
    };
    let only = |code: i32, same: &dyn Fn(&EventCommand) -> bool| {
        commands().filter(|c| c.code.to_i32() == code).all(same)
    };
    let one_chipset = only(CHANGE_MAP_TILESET, &|c| {
        c.parameters.first().copied() == chipset
    });
    let one_panorama = only(CHANGE_PBG, &|c| {
        let own = panorama.as_ref();
        own.is_some_and(|o| o.string == c.string && o.parameters == c.parameters)
    });
    for p in events.iter_mut().flat_map(|e| &mut e.pages) {
        p.event_commands.retain(|c| match c.code.to_i32() {
            CHANGE_MAP_TILESET => !one_chipset,
            CHANGE_PBG => !one_panorama,
            _ => true,
        });
    }
    if let Some(o) = out.as_object_mut() {
        o.insert("events".to_string(), json(&events)?);
    }
    Ok(out)
}

/// The dump at `dump` with each map of `asked` that is in `maps` on both sides
/// of its switch, as a directory of its own below `into`, named by what it
/// changes; the rest is the dump's, through symbolic links. `dump` itself if
/// there is none.
pub fn split(dump: &Path, asked: &Asked, maps: &[i32], into: &Path) -> Result<Sides> {
    let asked: BTreeMap<i32, i32> = asked.0.iter().map(|(&m, &s)| (m, s)).collect();
    let asked: Vec<(i32, i32)> = asked
        .into_iter()
        .filter(|(m, _)| maps.contains(m))
        .collect();
    if asked.is_empty() {
        return Ok(Sides {
            dump: dump.to_path_buf(),
            ..Sides::default()
        });
    }
    let game = Dump::open(dump)?;
    let mut raw: BTreeMap<i32, Value> = BTreeMap::new();
    let mut events: BTreeMap<i32, Vec<schema::Event>> = BTreeMap::new();
    for path in game.map_files()? {
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string());
        let id = stem.and_then(|s| s.strip_prefix("Map").and_then(|n| n.parse::<i32>().ok()));
        let Some(id) = id else { continue };
        let map = game.map_json(id as u32)?;
        events.insert(id, events_of(&map, id)?);
        raw.insert(id, map);
    }
    let others = Others {
        commons: game.section("commonevents")?,
        items: game.section("items")?,
        skills: game.section("skills")?,
    };
    let mut out = Sides::default();
    let last = raw.keys().last().copied().unwrap_or(0);
    for (next, &(map, switch)) in (last + 1..).zip(&asked) {
        if !raw.contains_key(&map) {
            crate::stop!("[[maps.by_switch]]: the game has no map {map}");
        }
        if let Some(why) = refused(map, switch, &events, &others) {
            crate::stop!(
                "[[maps.by_switch]]: map {map} cannot go by switch {switch}: {why}. Take it out of `maps` there"
            );
        }
        out.on.insert(next, Side { of: map, switch });
        out.says.push(format!(
            "  map {map} goes twice: with switch {switch} off, and as map {next} with it on"
        ));
    }
    let all = |c: &schema::CommonEvent| c.event_commands.clone();
    let everywhere: Vec<EventCommand> = others.commons.iter().flat_map(all).collect();
    let every = events.values().flatten().flat_map(|e| &e.pages);
    let recalls = every
        .flat_map(|p| &p.event_commands)
        .chain(&everywhere)
        .any(|c| c.code.to_i32() == RECALL_TO_LOCATION);
    let mut changed: BTreeMap<i32, Value> = BTreeMap::new();
    let mut added: BTreeMap<i32, Value> = BTreeMap::new();
    for (&id, s) in &out.on {
        let own = &events[&s.of];
        let commands = || {
            let pages = own.iter().flat_map(|e| &e.pages);
            pages.flat_map(|p| &p.event_commands).chain(&everywhere)
        };
        let named = commands().flat_map(|c| trim::names(c.code.to_i32(), &c.parameters));
        let named: BTreeSet<i32> = named.collect();
        let calls = |c: &&EventCommand| c.code.to_i32() == CALL_EVENT;
        // By its number, or by a variable's: then any that has commands.
        let called: BTreeSet<i32> = commands()
            .filter(calls)
            .filter(|c| c.parameters.first() == Some(&1))
            .filter_map(|c| c.parameters.get(1).copied())
            .collect();
        let any = commands()
            .filter(calls)
            .any(|c| c.parameters.first() == Some(&2));
        let called = |e: &schema::Event| {
            called.contains(&e.id) || any && e.pages.iter().any(|p| p.event_commands.len() > 1)
        };
        if recalls && commands().any(|c| c.code.to_i32() == MEMORIZE_LOCATION) {
            out.says.push(format!(
                "  map {}: WARNING, a RecallToLocation to a place memorized on it goes to its side with \
                 switch {} off",
                s.of, s.switch
            ));
        }
        for on in [false, true] {
            let mut theirs = side(own, s.switch, on, &named, &called);
            for p in theirs.iter_mut().flat_map(|e| &mut e.pages) {
                p.event_commands = routed(&p.event_commands, &out.on, Some((s.switch, on)));
            }
            let map = sided(&raw[&s.of], theirs, s.switch)?;
            if on {
                added.insert(id, map);
            } else {
                changed.insert(s.of, map);
            }
        }
    }
    for (&id, own) in &events {
        let pages = || own.iter().flat_map(|e| &e.pages);
        if changed.contains_key(&id) || !pages().any(|p| jumps_to(&p.event_commands, &out.on)) {
            continue;
        }
        let mut own = own.clone();
        for p in own.iter_mut().flat_map(|e| &mut e.pages) {
            p.event_commands = routed(&p.event_commands, &out.on, None);
        }
        let mut map = raw[&id].clone();
        if let Some(o) = map.as_object_mut() {
            o.insert("events".to_string(), json(&own)?);
        }
        changed.insert(id, map);
    }
    let mut commons = others.commons;
    for c in &mut commons {
        c.event_commands = routed(&c.event_commands, &out.on, None);
    }
    let commons = json(&commons)?;
    let mut tree = game.tree_json()?;
    if let Some(nodes) = tree.get_mut("maps").and_then(Value::as_array_mut) {
        for (&id, s) in &out.on {
            let own = nodes
                .iter()
                .find(|n| n.get("id") == Some(&s.of.into()))
                .cloned();
            let Some(mut own) = own else { continue };
            own["id"] = id.into();
            nodes.push(own);
        }
    }
    let mut parts: Vec<Vec<u8>> = vec![
        dump.to_string_lossy().into_owned().into_bytes(),
        commons.to_string().into_bytes(),
        tree.to_string().into_bytes(),
    ];
    for (id, map) in changed.iter().chain(&added) {
        parts.push(id.to_string().into_bytes());
        parts.push(map.to_string().into_bytes());
    }
    let key = rm2k_project::cache::key(&parts);
    out.dump = into.join(format!("dump-{}", &key[..16]));
    if out.dump.is_dir() {
        return Ok(out);
    }
    let aside = rm2k_project::cache::aside(&out.dump);
    let _ = std::fs::remove_dir_all(&aside);
    let changed: Vec<(u32, &Value)> = changed.iter().map(|(&id, m)| (id as u32, m)).collect();
    game.with_changes(&[("commonevents", &commons)], Some(&tree), &changed, &aside)?;
    let new = Dump::open(&aside)?;
    for (id, map) in &added {
        let path = new.map_path(*id as u32);
        std::fs::write(&path, map.to_string()).map_err(|e| crate::fail::io(&path, e))?;
        // Its cells, the same: the layers beside the JSON of the map it is.
        let cells = game.map_path(out.on[id].of as u32).with_extension("tiles");
        if let Ok(cells) = std::fs::canonicalize(&cells) {
            let beside = path.with_extension("tiles");
            std::os::unix::fs::symlink(cells, &beside).map_err(|e| crate::fail::io(&beside, e))?;
        }
    }
    if std::fs::rename(&aside, &out.dump).is_err() {
        let _ = std::fs::remove_dir_all(&aside);
        if !out.dump.is_dir() {
            crate::stop!(
                "{}: could not make the dump with both sides",
                out.dump.display()
            );
        }
    }
    Ok(out)
}
