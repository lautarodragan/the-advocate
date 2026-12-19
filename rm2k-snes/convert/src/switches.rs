//! Which switches something in the cartridge can turn on, and with them
//! which common events can run: what [`rm2k_rules::switches`] answers, over
//! the cartridge's maps, its troops, its common events and its tests.
//!
//! What asks it: the automatic and parallel common events' small pictures. A
//! set for one that never runs is tiles for nothing: see
//! `commons::picture_sets` in the event compiler. The copies of
//! [`crate::common_pages`] ask another thing, on which maps a command turns
//! it on.
//!
//! **The debug screen does not count**: it writes any switch, so counting it
//! would leave nothing out. A common event only it turns on runs all the
//! same, without its small pictures.

use crate::fail::Result;
use crate::game::{Command, Game, GameMap};
use ditto::schema;
use rm2k_rules::switches::{self, Runs, TurnedOn};
use rm2k_snes_events::codes::{TRIGGER_AUTOSTART, TRIGGER_PARALLEL};
use std::collections::BTreeSet;

/// The automatic and parallel common events whose switch nothing can turn on.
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
        .filter(|c| matches!(runs(c), Runs::On(s) if !on.can(s)))
        .map(|c| c.id)
        .collect())
}
