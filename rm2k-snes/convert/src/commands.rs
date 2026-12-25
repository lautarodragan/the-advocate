//! The pause menu's commands past RPG Maker 2000's five that open a screen
//! of the console's: Status and Order.
//!
//! A 2003 game's `System.menu_commands` says whether it has them, and its
//! terms what they are called. A 2000 game has neither, nor a term for
//! them: its project asks with their names, `[menu] status` and `[menu]
//! order` —or, for one cartridge, `--menu-status` and `--menu-order`—. What
//! the two screens write that no database says is `[menu.words]`, in any
//! game: RPG_RT 2003 has it in its program, in English.

use crate::fail::{Result, Stop};
use crate::options::Options;
use crate::settings::Settings;
use ditto::dump::Dump;
use ditto::schema::{Actor, Class, System, Terms};
use rm2k_snes_screens::status::{Commands, Words};
use serde::Deserialize;
use std::path::Path;

/// Status and Order in `System.menu_commands`.
const STATUS_2003: i16 = 5;
const ORDER_2003: i16 = 7;

/// `[menu]` of the project file, all of it optional.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Menu {
    status: Option<String>,
    order: Option<String>,
    words: Words,
}

/// The commands the cartridge's menu has: none, most games'.
pub fn of(settings: &Settings, options: &Options, dump: &Path) -> Result<Option<Commands>> {
    let menu: Menu = serde_json::from_value(settings.table_or_empty(&["menu"])?)
        .map_err(|e| Stop::new(format!("`[menu]` of the project file: {e}")))?;
    let dump = Dump::open(dump)?;
    let system: System = dump.section("system")?;
    let asked = Menu {
        status: options.menu_status.clone().or(menu.status),
        order: options.menu_order.clone().or(menu.order),
        words: menu.words,
    };
    commands(asked, &system, || Ok(dump.section::<Terms>("terms")?))
}

fn commands(
    asked: Menu,
    system: &System,
    terms: impl Fn() -> Result<Terms>,
) -> Result<Option<Commands>> {
    let (status, order) = if system.ldb_id == 2003 {
        if asked.status.is_some() || asked.order.is_some() {
            return Err(Stop::new(
                "`[menu] status` and `order` are an RPG Maker 2000 game's: a 2003 one says in its \
                 database, `System.menu_commands`, whether its menu has them, and their names in \
                 its terms",
            ));
        }
        let has = |command: i16| system.menu_commands.contains(&command);
        let terms = terms()?;
        (
            has(STATUS_2003).then_some(terms.status),
            has(ORDER_2003).then_some(terms.order),
        )
    } else {
        (asked.status, asked.order)
    };
    Ok((status.is_some() || order.is_some()).then_some(Commands {
        status,
        order,
        words: asked.words,
    }))
}

/// The texts the two screens compose at run time that no other does, for
/// their letters: see `letters.rs`.
pub fn texts(dump: &Path, commands: &Commands) -> Result<Vec<String>> {
    let w = &commands.words;
    let mut out = [
        &w.name,
        &w.class,
        &w.title,
        &w.condition,
        &w.confirm,
        &w.redo,
    ]
    .map(String::clone)
    .to_vec();
    if commands.status.is_some() {
        let dump = Dump::open(dump)?;
        let actors: Vec<Actor> = dump.section("actors")?;
        out.extend(actors.into_iter().map(|a| a.title));
        if dump.has_section("classes") {
            let classes: Vec<Class> = dump.section("classes")?;
            out.extend(classes.into_iter().map(|c| c.name));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(ldb_id: i32, menu_commands: &[i16]) -> System {
        System {
            ldb_id,
            menu_commands: menu_commands.to_vec(),
            ..Default::default()
        }
    }

    fn terms() -> Result<Terms> {
        Ok(Terms {
            status: "Estado".into(),
            order: "Orden".into(),
            ..Default::default()
        })
    }

    fn asked(status: Option<&str>) -> Menu {
        Menu {
            status: status.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn a_2003_game_s_are_its_database_s() {
        let of = |list: &[i16]| commands(asked(None), &system(2003, list), terms).unwrap();
        let both = of(&[1, 5, 7]).unwrap();
        assert_eq!(both.labels(), ["Estado", "Orden"]);
        let status = of(&[1, 2, 3, 5, 8, 4]).unwrap();
        assert_eq!((status.status.is_some(), status.order), (true, None));
        assert_eq!(of(&[1, 6, 8]), None);
    }

    /// Its `menu_commands` is the 2003 field's default and says nothing.
    #[test]
    fn a_2000_game_s_are_its_project_s() {
        let game = system(0, &[1, 5, 7]);
        assert_eq!(commands(asked(None), &game, terms).unwrap(), None);
        let status = commands(asked(Some("Hero")), &game, terms).unwrap();
        assert_eq!(status.unwrap().labels(), ["Hero"]);
    }

    #[test]
    fn a_2003_game_s_project_cannot_ask() {
        assert!(commands(asked(Some("Status")), &system(2003, &[1]), terms).is_err());
    }
}
