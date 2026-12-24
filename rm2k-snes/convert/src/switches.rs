//! Which switches something in the cartridge can turn on, and with them
//! which common events can run: what [`rm2k_rules::switches`] answers, over
//! the cartridge's maps, its troops, its common events and its tests.
//!
//! What asks it: the automatic and parallel common events' pictures, the
//! small and the big. Those of one that never runs are tiles for nothing: see
//! `commons::picture_sets` in the event compiler, and `common_bigs` in
//! `convert.rs`. The copies of
//! [`crate::common_pages`] ask another thing, on which maps a command turns
//! it on.
//!
//! **The debug screen does not count**: it writes any switch, so counting it
//! would leave nothing out. A common event only it turns on runs all the
//! same, without its pictures: their commands are accepted and show nothing.

use crate::fail::Result;
use crate::game::{Command, Game, GameMap};
use ditto::schema;
use rm2k_rules::switches::{self, Runs, TurnedOn};
use rm2k_snes_events::codes::{TRIGGER_AUTOSTART, TRIGGER_PARALLEL};
use std::collections::{BTreeMap, BTreeSet};

/// Of `switches`, whether something that is not a map's page can turn one on:
/// an item, a skill, a battle, one of the tests' commands in `extra`, or a
/// common event, whoever runs it. Then it can be on on any map: see
/// `switch_reach` in [`crate::scan`].
pub fn turned_on_anywhere(
    game: &Game,
    extra: &[Command],
    switches: &BTreeSet<i32>,
) -> Result<bool> {
    let dump = ditto::dump::Dump::open(&game.dump)?;
    let skills: Vec<schema::Skill> = dump.section("skills")?;
    let on = TurnedOn::of(&switches::Game {
        items: &game.db.items,
        skills: &skills,
        enemies: &game.db.enemies,
        actors: &game.db.actors,
        commands: (game.db.troops.values())
            .flat_map(|t| &t.pages)
            .flatten()
            .chain(game.db.common_events.values().flatten())
            .chain(extra)
            .map(|c| (c.code, c.parameters.as_slice()))
            .collect(),
        routes: Vec::new(),
        commons: BTreeMap::new(),
        called: BTreeSet::new(),
    });
    Ok(switches.iter().any(|&s| on.can(s)))
}

/// What the switch of common event `id` is, if it runs by itself while one is
/// on.
pub fn runs_on(game: &Game, id: i32) -> Result<Option<i32>> {
    let dump = ditto::dump::Dump::open(&game.dump)?;
    let commons: Vec<schema::CommonEvent> = dump.section("commonevents")?;
    Ok(commons
        .iter()
        .find(|c| c.id == id)
        .filter(|c| {
            c.switch_flag && matches!(c.trigger.to_i32(), TRIGGER_AUTOSTART | TRIGGER_PARALLEL)
        })
        .map(|c| c.switch_id))
}

/// The automatic and parallel common events nothing can run: nothing turns
/// their switch on, and nothing that runs calls them.
/// `maps` are the cartridge's, `extra` its tests' commands, and `called`
/// the common events its custom menus run before a page.
pub fn never_run(
    game: &Game,
    maps: &[&GameMap],
    extra: &[Command],
    called: BTreeSet<i32>,
) -> Result<BTreeSet<i32>> {
    fn line(c: &Command) -> switches::Command<'_> {
        (c.code, c.parameters.as_slice())
    }
    let dump = ditto::dump::Dump::open(&game.dump)?;
    let skills: Vec<schema::Skill> = dump.section("skills")?;
    let commons: Vec<schema::CommonEvent> = dump.section("commonevents")?;
    let runs = |c: &schema::CommonEvent| match c.trigger.to_i32() {
        TRIGGER_AUTOSTART | TRIGGER_PARALLEL if c.switch_flag => Runs::On(c.switch_id),
        TRIGGER_AUTOSTART | TRIGGER_PARALLEL => Runs::Always,
        _ => Runs::Called,
    };
    let pages = || maps.iter().flat_map(|m| &m.events).flat_map(|e| &e.pages);
    let on = TurnedOn::of(&switches::Game {
        items: &game.db.items,
        skills: &skills,
        enemies: &game.db.enemies,
        actors: &game.db.actors,
        commands: pages()
            .flat_map(|p| &p.commands)
            .chain(game.db.troops.values().flat_map(|t| &t.pages).flatten())
            .chain(extra)
            .map(line)
            .collect(),
        routes: pages().flat_map(|p| &p.switches_on).copied().collect(),
        commons: commons
            .iter()
            .map(|c| {
                let own = game.db.common_events.get(&c.id).into_iter().flatten();
                (c.id, (runs(c), own.map(line).collect()))
            })
            .collect(),
        called,
    });
    Ok(commons
        .iter()
        .filter(|c| matches!(runs(c), Runs::On(s) if !on.can(s)) && !on.calls(c.id))
        .map(|c| c.id)
        .collect())
}
