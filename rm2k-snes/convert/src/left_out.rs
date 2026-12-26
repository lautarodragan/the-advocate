//! What is said of a map the console has no room for: its whole report in
//! `degradations.json`, under `maps_left_out`, the same as text in the
//! converter's log, and a few lines at the end of `advocate build`.
//!
//! The report is Wally's —[`wally::report`]— for a map that fits no VRAM
//! layout, which is nearly all of them; for one that fits there and stops at
//! something else, what stopped it says it, with the same fields: [`of_grid`]
//! and [`of_words`].

use crate::fail::{Result, Stop};
use crate::stage::Files;
use rm2k_snes_mapdata::materials::GridWay;
use serde::{Deserialize, Serialize};
use serde_json::Value;
pub use wally::report::Report;
use wally::report::{ids, Stats, Tried, WayOut, BOOK};

/// The key of `degradations.json`.
pub const KEY: &str = "maps_left_out";

/// A map left out, as the file has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LeftOut {
    pub map: i32,
    /// As RPG Maker's editor names it: `Map 0028 "Asgars Schloss"`.
    pub name: String,
    #[serde(flatten)]
    pub report: Report,
    /// How to see it in the original.
    pub see_the_original: String,
}

/// What Wally's answer of a map says of why it does not fit, if it does not.
pub fn read(written: &Files) -> Result<Option<Report>> {
    let Some(text) = written.get(wally::stage::LEFT_OUT) else {
        return Ok(None);
    };
    serde_json::from_slice(text)
        .map(Some)
        .map_err(|e| Stop::new(format!("{}: {e}", wally::stage::LEFT_OUT)))
}

/// The report of a map whose table of blocks does not fit in WRAM: `ways`,
/// what [`rm2k_snes_mapdata::materials::grid_ways`] says of its grid.
pub fn of_grid(stats: Stats, map: i32, blocks: usize, most: usize, ways: &[GridWay]) -> Report {
    let entry = |way: &GridWay| Tried {
        strategy: way.name.to_string(),
        what: way.what.to_string(),
        why: way.why.clone(),
        explained_in: format!("{BOOK}{GRID_PAGE}"),
        ..Tried::default()
    };
    let (tried, not): (Vec<&GridWay>, Vec<&GridWay>) = ways.iter().partition(|w| w.tried);
    Report {
        problem: vec![format!(
            "it has {blocks} different cells of 16x16 pixels, and the table of what each draws does not \
             fit in the console's WRAM, wherever the map's grid goes. Its tiles do fit in the VRAM"
        )],
        strategies_tried: tried.into_iter().map(entry).collect(),
        strategies_not_qualified_for: not.into_iter().map(entry).collect(),
        ways_out: vec![
            WayOut {
                what: format!("draw the map with {most} different cells at the most"),
                how: format!("in maps/Map{map:04}.tiles in the game's data/"),
                gives: "two cells with the same tile below and the same above are one".to_string(),
                edits: Vec::new(),
                explained_in: format!("{BOOK}{GRID_PAGE}"),
            },
            excluded(map),
        ],
        stats,
        ..Report::default()
    }
}

/// Where the grid and its blocks are explained.
const GRID_PAGE: &str = "internals/maps.html#a-grid-too-big-for-wram-stays-in-the-cartridge";

/// The report of a map that fits the VRAM and stopped at something with no
/// more than its words for it.
pub fn of_words(stats: Stats, map: i32, why: &str) -> Report {
    Report {
        problem: vec![why.to_string()],
        ways_out: vec![excluded(map)],
        stats,
        ..Report::default()
    }
}

/// The way out there always is.
fn excluded(map: i32) -> WayOut {
    WayOut::excluded(map)
}

impl LeftOut {
    pub fn new(map: i32, name: &str, report: Report) -> LeftOut {
        let (x, y) = report.stats.open_cell;
        LeftOut {
            map,
            name: format!("Map {map:04} {name:?}"),
            see_the_original: format!(
                "easyrpg-player --project-path <the game's folder> --new-game --start-map-id {map} \
                 --start-position {x} {y}"
            ),
            report,
        }
    }

    /// The whole of it, for the log.
    pub fn text(&self) -> Vec<String> {
        let mut out = vec![format!("  {}: left out of the cartridge", self.name)];
        let mut part = |title: &str, lines: Vec<String>| {
            if !lines.is_empty() {
                out.push(format!("    {title}:"));
                // One under another goes under its dash.
                out.extend(lines.into_iter().map(|l| match l.strip_prefix("  ") {
                    Some(under) => format!("          {under}"),
                    None => format!("      - {l}"),
                }));
            }
        };
        let r = &self.report;
        part("stats", vec![stats(&r.stats)]);
        part("problem", r.problem.clone());
        part(
            "what asks for its sprite tiles",
            r.sprites_asked_by
                .iter()
                .map(|a| {
                    let events = match a.events.len() {
                        0 => String::new(),
                        n => format!(", for {n} event(s), {}", ids(a.events.iter().copied())),
                    };
                    format!("{}: {} tiles{events}", a.what, a.sprite_tiles)
                })
                .collect(),
        );
        let strategy = |t: &Tried| {
            let with = match t.together_with.as_slice() {
                [] => String::new(),
                with => format!(" (together with {})", with.join(", ")),
            };
            format!("{}{with}: {}", t.strategy, t.why)
        };
        part(
            "strategies tried",
            r.strategies_tried.iter().map(strategy).collect(),
        );
        part(
            "strategies the map did not qualify for",
            r.strategies_not_qualified_for
                .iter()
                .map(strategy)
                .collect(),
        );
        part("ways out", r.ways_out.iter().flat_map(way_out).collect());
        part("see the original", vec![self.see_the_original.clone()]);
        out
    }

    /// The few lines `advocate build` ends with.
    pub fn summary(&self) -> Vec<String> {
        let r = &self.report;
        let names = |of: &[Tried]| {
            let names: Vec<&str> = of.iter().map(|t| t.strategy.as_str()).collect();
            names.join(", ")
        };
        let mut out = vec![format!("{} is left out: {}", self.name, stats(&r.stats))];
        out.extend(r.problem.iter().take(2).map(|p| format!("  problem: {p}")));
        if !r.strategies_tried.is_empty() {
            out.push(format!(
                "  tried, and not enough: {}; it did not qualify for: {}",
                names(&r.strategies_tried),
                match r.strategies_not_qualified_for.as_slice() {
                    [] => "none".to_string(),
                    not => names(not),
                }
            ));
        }
        let ways = r.ways_out.iter().map(|w| w.what.as_str());
        out.push(format!(
            "  ways out, how and what each gives in the file: {}",
            ways.collect::<Vec<_>>().join("; ")
        ));
        out
    }
}

/// A way out as lines: the first of its edits, which are the ones that give
/// the most, and how many more the file has.
fn way_out(w: &WayOut) -> Vec<String> {
    let mut out = vec![format!(
        "{}: {}. {} ({})",
        w.what, w.how, w.gives, w.explained_in
    )];
    out.extend(
        w.edits
            .iter()
            .take(EDITS_SAID)
            .map(|e| format!("  edit: {e}")),
    );
    match w.edits.len().saturating_sub(EDITS_SAID) {
        0 => {}
        n => out.push(format!("  and {n} edit(s) more, in the file")),
    }
    out
}

/// How many edits of a way out the log says: a screenful is no use there, and
/// the file has them all.
const EDITS_SAID: usize = 5;

/// The map in a line.
fn stats(s: &Stats) -> String {
    let mut said = vec![
        format!("{}x{} cells", s.width, s.height),
        format!("{} events", s.events),
    ];
    if s.events_left_out_for_ram > 0 {
        said.push(format!(
            "{} of them left out before, for the console's RAM",
            s.events_left_out_for_ram
        ));
    }
    said.push(format!("{} as sprites", s.events_as_sprites));
    if s.events_in_the_map > 0 {
        let of_those = match s.events_in_the_map_left_out_for_ram {
            0 => String::new(),
            n => format!(" ({n} of those the RAM left out)"),
        };
        said.push(format!(
            "{} drawn into the map{of_those}",
            s.events_in_the_map
        ));
    }
    if s.events_that_draw_nothing > 0 {
        said.push(format!("{} that draw nothing", s.events_that_draw_nothing));
    }
    said.push(format!("ChipSet {:?}", s.chipset));
    if let Some(panorama) = &s.panorama {
        said.push(format!("panorama {panorama:?}"));
    }
    if s.loops {
        said.push("it loops".to_string());
    }
    if let (Some(mode), Some(bits)) = (s.snes_mode, s.ground_bits) {
        said.push(format!(
            "at the nearest in the console's mode {mode}, its ground at {bits} bits"
        ));
    }
    if !s.project_has_on.is_empty() {
        said.push(format!(
            "the project has on {}",
            s.project_has_on.join(", ")
        ));
    }
    said.join(", ")
}

/// `value` as serde writes it indented, from `indent` on, but for a list of
/// numbers, which goes on one line.
pub fn pretty(value: &Value, indent: usize) -> String {
    let inner = " ".repeat(indent + 2);
    let end = " ".repeat(indent);
    match value {
        Value::Array(items) if items.iter().any(|i| !i.is_number()) => {
            let items = items.iter().map(|i| pretty(i, indent + 2));
            let items: Vec<String> = items.map(|i| format!("{inner}{i}")).collect();
            format!("[\n{}\n{end}]", items.join(",\n"))
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(Value::to_string).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Object(map) if !map.is_empty() => {
            let items = map.iter().map(|(k, v)| {
                let key = Value::from(k.as_str());
                format!("{inner}{key}: {}", pretty(v, indent + 2))
            });
            format!("{{\n{}\n{end}}}", items.collect::<Vec<_>>().join(",\n"))
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rm2k_snes_mapdata::materials::{grid_ways, BEHIND_ROOM};
    use serde_json::json;

    /// A report read back is the one written: its events are under a
    /// `flatten`, where serde does not read a number for a key on its own.
    #[test]
    fn a_report_reads_back_and_its_events_are_written_by_their_ends() {
        let report = Report {
            events: [(3, "event 0003 \"tree\" at (9, 5)".to_string())].into(),
            sprites_asked_by: vec![wally::report::Asks {
                what: "CharSet Folk".to_string(),
                sprite_tiles: 16,
                drawings: 1,
                events: vec![3, 4, 5, 9],
            }],
            ..Report::default()
        };
        let told = LeftOut::new(9, "Attic", report);
        assert_eq!(told.name, "Map 0009 \"Attic\"");
        let text = pretty(&json!(told), 0);
        assert!(text.contains("\"events\": \"3-5, 9\""), "{text}");
        assert!(text.contains("\"open_cell\": [0, 0]"), "{text}");
        assert_eq!(serde_json::from_str::<LeftOut>(&text).unwrap(), told);
        // With no list of numbers it is serde's own.
        let plain = json!({"a": [], "b": {}, "c": [{"d": "e"}], "f": null});
        let read: Value = serde_json::from_str(&pretty(&plain, 0)).unwrap();
        assert_eq!(read, plain);
    }

    /// A map whose blocks do not fit in WRAM says where its grid could go
    /// and by how much each passes.
    #[test]
    fn a_table_of_blocks_too_big_says_by_how_much() {
        let (cells, blocks) = (4356, 4000);
        let ram = blocks * 17;
        let ways = grid_ways(cells, blocks, ram);
        let told = of_grid(Stats::default(), 561, blocks, BEHIND_ROOM / 17, &ways);
        let tried: Vec<&str> = (told.strategies_tried.iter())
            .map(|t| t.strategy.as_str())
            .collect();
        assert_eq!(tried, ["grid-of-two-bytes-a-cell", "grid-in-the-cartridge"]);
        let over = format!("{} too many", ram - BEHIND_ROOM);
        assert!(told.strategies_tried[1].why.ends_with(&over), "{told:#?}");
        let not = &told.strategies_not_qualified_for[0];
        assert!(not.why.contains("the map has 4000"), "{not:?}");
    }
}
