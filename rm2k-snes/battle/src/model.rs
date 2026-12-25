//! What the rest of the conversion writes of the battle —the second call
//! of the stage, after the pages compiled—.
//!
//! Until 2026-11-27 it also answered, as JSON, the battle played
//! (`simulate`), its victory lines, a change of experience and a skill
//! used from the menu, for whoever tested a console against them; with
//! the binary that asked them gone, only the crate's tests did, and they
//! went on 2026-11-29.

use crate::db::Db;
use crate::fail::{Bad, Result};
use crate::rules::{self, ACTIONS_MAX};
use crate::screen::{self, BA_ENEMY_NAME_WIDTH, BA_ITEM_COLUMNS, BA_NAME_WIDTH, BA_STATE_WIDTH};
use rm2k_snes_text::cells;
use rm2k_snes_text::font::Font;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The file `model` writes.
pub const MODEL_FILE: &str = "model.json";

/// What `model` is asked:
///
/// ```json
/// {"actors": [11, 12], "troops": [82, 97], "items": [1, 2],
///  "skill_pairs": [[11, 131], [11, 146]], "item_name_width": 20}
/// ```
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct ModelRequest {
    /// The ones that can be in the party.
    pub actors: Vec<i32>,
    /// The ones the cartridge's battles ask for, in the compiler's order.
    pub troops: Vec<i32>,
    /// The ones the cartridge knows.
    pub items: Vec<i32>,
    /// Every (actor, skill) the compiler gave a slot, in the slots' order.
    pub skill_pairs: Vec<(i32, i32)>,
    /// How many places the skill list gives a cost: [`rules::cost_digits`].
    #[serde(default = "cost_digits_min")]
    pub cost_digits: usize,
    /// How much of an item's name the item screens write, which is theirs.
    pub item_name_width: usize,
    /// The letters the text screens carry, which an item's name in a
    /// victory line keeps. Missing or null, none.
    #[serde(default)]
    pub letters: Option<Vec<char>>,
    /// The game's font, as the screens stage takes it: with it, the answer
    /// says which names the battle cuts and how many pairs of tiles its
    /// busiest lists ask for. Missing, the console's, and nothing measured.
    #[serde(default)]
    pub font: Option<String>,
    #[serde(default)]
    pub letter_spacing: Option<i64>,
    #[serde(default)]
    pub exfont: Option<String>,
}

fn cost_digits_min() -> usize {
    rules::COST_DIGITS_MIN
}

impl ModelRequest {
    /// A request as JSON, or why not.
    pub fn of(request: &Value) -> Result<ModelRequest> {
        ModelRequest::deserialize(request).map_err(|e| Bad::new(format!("the request: {e}")))
    }
}

/// What `model` answers: what the rest of the conversion writes of the
/// battle.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Model {
    /// The geometry of the battle's text screen, by name: see
    /// [`screen::layout`].
    pub layout: Value,
    /// The enemies of the troops the cartridge carries, and what each can
    /// do, `(rating, skill or none for the attack, effective)`.
    pub enemies: Vec<i32>,
    pub actions: BTreeMap<i32, Vec<(i64, Option<i32>, bool)>>,
    /// Every skill the battle can see cast, and those leveling up teaches.
    pub skills: Vec<i32>,
    pub taught: Vec<i32>,
    /// The level each skill pair of the request is learned at.
    pub pair_levels: Vec<i64>,
    /// Per item of the request: who the battle lets use it
    /// —[`rules::item_in_battle`]; its list carries every item held, and the
    /// others grey—, and the skill it casts there and on the map, 0 none.
    pub item_battle: Vec<u8>,
    pub item_skill: Vec<i32>,
    pub item_map_skill: Vec<i32>,
    pub troops: Vec<TroopReward>,
    pub texts: Texts,
    /// Only with the font: the names the battle cuts, by place; how many
    /// pairs of tiles its busiest lists ask for; and why the party's line
    /// does not fit, if it does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<Vec<Cut>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pairs: Option<PairsAsked>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party_line: Option<String>,
}

/// What a troop gives when it is beaten.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TroopReward {
    pub id: i32,
    pub exp: i64,
    pub gold: i64,
}

/// The battle's texts: the LDB's terms, and by number each enemy's name,
/// each skill's and each actor's commands.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Texts {
    /// The victory term, split in the lines the window gives it.
    pub victory: Vec<String>,
    pub attack: String,
    pub defend: String,
    pub escape: String,
    pub revived: String,
    pub dead: String,
    /// Each actor's skill command —`rules::command_names`—, and the rows of
    /// its command window, top to bottom: their texts and what each does,
    /// `rules::actor_commands`.
    pub skill_commands: BTreeMap<i32, String>,
    pub commands: BTreeMap<i32, Vec<String>>,
    pub command_kinds: BTreeMap<i32, Vec<i64>>,
    pub enemies: BTreeMap<i32, String>,
    pub skills: BTreeMap<i32, SkillText>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SkillText {
    pub name: String,
    pub description: String,
}

/// The names the battle cuts in one place: each `(name, its pixels, what
/// shows)`, and the cells the place has.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Cut {
    pub place: String,
    pub cells: usize,
    pub names: Vec<(String, usize, String)>,
}

/// How many pairs of tiles of the text layer the battle's busiest lists
/// ask for: the skill list, with the actor who asks the most and how many
/// skills that actor can know, and the item list.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PairsAsked {
    pub skills: usize,
    pub skills_actor: i32,
    pub skills_known: usize,
    pub items: usize,
}

/// The answer to `model`: see [`Model`].
pub fn model(db: &Db, request: &ModelRequest) -> Result<Model> {
    let actors = request.actors.clone();
    let troops = request.troops.clone();
    let items = request.items.clone();
    let name_width = request.item_name_width;
    let pairs = request.skill_pairs.clone();
    let skill_columns = screen::list_columns(request.cost_digits);

    // The troops the database has, in the cartridge's order, and the
    // enemies that form them.
    let used: Vec<i32> = troops
        .into_iter()
        .filter(|t| db.troops.contains_key(t))
        .collect();
    let mut enemies = BTreeSet::new();
    for &t in &used {
        for m in &db.troop(t)?.members {
            enemies.insert(m.enemy_id);
        }
    }
    let enemies: Vec<i32> = enemies.into_iter().collect();

    // What each enemy can do, and the skills of those actions: the console
    // weighs at most `ACTIONS_MAX`, and carries the rating in seven bits.
    let mut actions = BTreeMap::new();
    let mut skills = BTreeSet::new();
    for &e in &enemies {
        let theirs = rules::actions_of_enemy(db, e)?;
        if theirs.len() > ACTIONS_MAX {
            return Err(Bad::new(format!(
                "enemy {e} brings {} actions and the console weighs {ACTIONS_MAX}",
                theirs.len()
            )));
        }
        for a in &theirs {
            if !(0 < a.rating && a.rating < 0x80) {
                return Err(Bad::new(format!(
                    "enemy {e} brings an action with rating {} and the console carries it in \
                     seven bits",
                    a.rating
                )));
            }
            skills.extend(a.skill);
        }
        actions.insert(
            e,
            theirs
                .iter()
                .map(|a| (a.rating, a.skill, a.effective))
                .collect(),
        );
    }
    // And the ones the party can end up knowing that the battle offers:
    // every pair the compiler knows of, not only the learning table's.
    for &(a, h) in &pairs {
        if actors.contains(&a) && rules::skill_usable(db.skill(h)?) {
            skills.insert(h);
        }
    }
    // And the ones a special item casts —`item_skill_in_battle`—, which
    // the console runs down the same path as an actor's.
    let mut item_skill = Vec::new();
    for &i in &items {
        let h = rules::item_skill_in_battle(db, db.item(i)?);
        skills.extend(h);
        item_skill.push(h.unwrap_or(0));
    }
    // And the ones it casts from the items screen —`item_skill_on_the_map`—,
    // which the skills screen's effect runs: not the battle's, but its rows
    // are the same `skill_*` tables.
    let mut item_map_skill = Vec::new();
    for &i in &items {
        let h = rules::item_skill_on_the_map(db, db.item(i)?);
        skills.extend(h);
        item_map_skill.push(h.unwrap_or(0));
    }
    let skills: Vec<i32> = skills.into_iter().collect();
    // The ones leveling up teaches —`SetLevel`'s, clamped to the actor's
    // range—, whose whole name the level-up line says. Not only past the
    // starting level, which is all a victory reaches: `ChangeLevel` and
    // `ChangeExp` can take an actor below it and back up, and a skill
    // forgotten on the way is learned and named again. Only level 1 is
    // never reached going up. The victory checks its line only with the
    // ones it can say, past the starting level.
    let (mut taught, mut taught_in_victory) = (BTreeSet::new(), BTreeSet::new());
    for &(a, h) in &pairs {
        if let (true, Some(actor)) = (actors.contains(&a), db.actors.get(&a)) {
            let level = rules::level_learned(actor, h);
            if level > 1 {
                taught.insert(h);
            }
            if level > rm2k_rules::actor::initial_level(actor) {
                taught_in_victory.insert(h);
            }
        }
    }
    let taught: Vec<i32> = taught.into_iter().collect();
    let pair_levels: Vec<i64> = pairs
        .iter()
        .map(|&(a, h)| {
            db.actors
                .get(&a)
                .map_or(0, |actor| rules::level_learned(actor, h))
        })
        .collect();
    let mut item_battle = Vec::new();
    for &i in &items {
        item_battle.push(rules::item_in_battle(db, db.item(i)?));
    }
    // What the battle writes with the game's font, if the request says it
    // —`font` and `letter_spacing`, as the screens stage takes them—: the
    // names it cuts, and how many pairs of tiles of the text layer its
    // busiest lists ask for.
    let mut party_line = None;
    let game_font = match &request.font {
        None => None,
        Some(spec) => Some(font_named(
            spec,
            request.letter_spacing.unwrap_or(0),
            request.exfont.as_deref(),
        )?),
    };
    let (cut, pairs_asked) = match &game_font {
        None => (None, None),
        Some(font) => {
            let font = font.clone();
            // Every item: the list carries every one held, grey the ones it
            // cannot use (`ba_items_list` in the runtime).
            let mut usable = Vec::new();
            for &i in &items {
                usable.push(db.item(i)?.name.clone());
            }
            let mut commands = Vec::new();
            let mut known: BTreeMap<i32, BTreeSet<i32>> = BTreeMap::new();
            for &a in &actors {
                // Trimmed, as `screen::command_text` writes them.
                commands.extend(
                    rules::command_names(db, a)?
                        .iter()
                        .map(|n| n.trim().to_string()),
                );
                known.insert(a, BTreeSet::new());
            }
            for &(a, h) in &pairs {
                if let Some(theirs) = known.get_mut(&a) {
                    if rules::skill_usable(db.skill(h)?) {
                        theirs.insert(h);
                    }
                }
            }
            let party_skills: BTreeSet<i32> = known.values().flatten().copied().collect();
            let enemy_names: Vec<String> = enemies
                .iter()
                .map(|&e| Ok(db.enemy(e)?.name.clone()))
                .collect::<Result<_>>()?;
            let skill_names: Vec<String> = party_skills
                .iter()
                .map(|&h| Ok(db.skill(h)?.name.clone()))
                .collect::<Result<_>>()?;
            let actor_names: Vec<String> = actors
                .iter()
                .filter_map(|a| db.actors.get(a))
                .map(|a| a.name.clone())
                .collect();
            // Any of the database's: which ones an actor can come to hold is
            // not looked at.
            let mut states = vec![db.terms.normal_status.clone(), screen::dead_text(db)?];
            for state in db.states.values() {
                if !state.name.is_empty() && !states.contains(&state.name) {
                    states.push(state.name.clone());
                }
            }
            let mut all_commands = commands.clone();
            all_commands.extend(
                [
                    &db.terms.command_attack,
                    &db.terms.command_defend,
                    &db.terms.command_item,
                    &db.terms.battle_escape,
                ]
                .map(|t| screen::command_text(t)),
            );
            let places = [
                (
                    "actor names in the battle",
                    &actor_names,
                    WHOLE,
                    BA_NAME_WIDTH,
                ),
                ("states in the battle", &states, WHOLE, BA_STATE_WIDTH),
                (
                    "enemy names in the battle",
                    &enemy_names,
                    WHOLE,
                    BA_ENEMY_NAME_WIDTH,
                ),
                (
                    "skill names in the battle",
                    &skill_names,
                    WHOLE,
                    skill_columns.name_cells,
                ),
                (
                    "item names in the battle",
                    &usable,
                    name_width,
                    BA_ITEM_COLUMNS.name_cells,
                ),
                (
                    "commands in the battle",
                    &all_commands,
                    screen::BA_COMMAND_WIDTH,
                    screen::BA_COMMAND_CELLS,
                ),
            ];
            party_line = screen::check_party_line(&font, &db.terms.hp_short, &db.terms.sp_short);
            let cut: Vec<Cut> = places
                .iter()
                .filter_map(|(place, names, letters, cells)| {
                    cut_in_cells(&font, place, names, *letters, *cells)
                })
                .collect();
            let lists = BusiestLists {
                font: &font,
                skills: skill_columns,
            };
            let mut skills_asked = (0, 0, 0);
            for (&a, theirs) in &known {
                let names: Vec<(String, String)> = theirs
                    .iter()
                    .map(|&h| Ok((db.skill(h)?.name.clone(), db.skill(h)?.description.clone())))
                    .collect::<Result<_>>()?;
                skills_asked = skills_asked.max((lists.skill_list(&names), a, names.len()));
            }
            let items_asked = lists.item_list(&usable, name_width);
            (
                Some(cut),
                Some(PairsAsked {
                    skills: skills_asked.0,
                    skills_actor: skills_asked.1,
                    skills_known: skills_asked.2,
                    items: items_asked,
                }),
            )
        }
    };
    let mut troop_list = Vec::new();
    let (mut exp_max, mut gold_max) = (0, 0);
    for &t in &used {
        let (exp, gold) = (rules::troop_exp(db, t)?, rules::troop_gold(db, t)?);
        exp_max = exp_max.max(exp);
        gold_max = gold_max.max(gold);
        troop_list.push(TroopReward { id: t, exp, gold });
    }

    // The texts. The victory term has to fit in the lines the window leaves
    // it, and every line the victory builds in its width.
    let t = &db.terms;
    let victory = screen::victory_lines_in(&t.victory, game_font.as_ref())?;
    if victory.len() > screen::BA_VICTORY_TERM_MAX {
        return Err(Bad::new(format!(
            "the victory term takes {} lines and the window leaves it {}: {victory:?}",
            victory.len(),
            screen::BA_VICTORY_TERM_MAX
        )));
    }
    let mut drop_names = BTreeSet::new();
    for &e in &enemies {
        let drop = db.enemy(e)?.drop_id;
        if drop != 0 {
            drop_names.insert(drop);
        }
    }
    let mut drop_texts = Vec::new();
    for d in drop_names {
        drop_texts.push(db.item(d)?.name.clone());
    }
    let actor_names: Vec<String> = actors
        .iter()
        .filter_map(|a| db.actors.get(a))
        .map(|a| a.name.clone())
        .collect();
    let mut taught_names = Vec::new();
    for &h in &taught_in_victory {
        taught_names.push(db.skill(h)?.name.clone());
    }
    screen::check_victory(
        db,
        exp_max,
        &actor_names,
        &taught_names,
        gold_max,
        &drop_texts,
        name_width,
        request.letters.as_deref().unwrap_or_default(),
        game_font.as_ref(),
    )?;

    let mut enemy_names = BTreeMap::new();
    for &e in &enemies {
        enemy_names.insert(e, db.enemy(e)?.name.clone());
    }
    let mut skill_texts = BTreeMap::new();
    for &h in &skills {
        let s = db.skill(h)?;
        skill_texts.insert(
            h,
            SkillText {
                name: s.name.clone(),
                description: s.description.clone(),
            },
        );
    }
    // Each actor's commands, as `rules::command_names` names them: the
    // skill one alone until 2026-10-20, which is why it has its own entry.
    let mut skill_commands = BTreeMap::new();
    let mut actor_commands = BTreeMap::new();
    let mut command_kinds = BTreeMap::new();
    for &a in &actors {
        let names = rules::command_names(db, a)?.map(|n| screen::command_text(&n));
        skill_commands.insert(a, names[screen::BA_COMMAND_SKILL as usize].clone());
        let rows = rules::actor_commands(db, a)?;
        actor_commands.insert(
            a,
            rows.iter().map(|(_, n)| screen::command_text(n)).collect(),
        );
        command_kinds.insert(a, rows.iter().map(|&(k, _)| k).collect());
    }
    Ok(Model {
        layout: screen::layout(request.cost_digits),
        enemies,
        actions,
        skills,
        taught,
        pair_levels,
        item_battle,
        item_skill,
        item_map_skill,
        troops: troop_list,
        texts: Texts {
            victory,
            attack: screen::command_text(&t.command_attack),
            defend: screen::command_text(&t.command_defend),
            escape: screen::command_text(&t.battle_escape),
            revived: screen::revived_text(db)?,
            dead: screen::dead_text(db)?,
            skill_commands,
            commands: actor_commands,
            command_kinds,
            enemies: enemy_names,
            skills: skill_texts,
        },
        // Only with the font: without it there is nothing to measure.
        party_line,
        cut,
        pairs: pairs_asked,
    })
}

/// The font `spec` names, as the screens stage draws it.
fn font_named(spec: &str, spacing: i64, exfont: Option<&str>) -> Result<Font> {
    Font::named(spec, rm2k_snes_text::font::MINCHO)
        .and_then(|f| f.with_spacing(spacing))
        .and_then(|f| f.with_exfont_of(exfont.map(std::path::Path::new)))
        .map_err(Bad::new)
}

/// How many letters the cartridge keeps of an enemy's or a skill's name:
/// all of them —see `screen.rs`, above `TL_RECORD`—, so only the pixels cut.
const WHOLE: usize = usize::MAX;

/// The names of `names` the battle cuts: the cartridge keeps `letters` of
/// each, and of those, the ones whose advances add up to `cells` cells
/// —the console's `scr_cap`—. `{"place", "cells", "names": [[name, its
/// pixels, what shows]]}`, or nothing if none is cut.
fn cut_in_cells(
    font: &Font,
    place: &str,
    names: &[String],
    letters: usize,
    cells: usize,
) -> Option<Cut> {
    let mut seen = BTreeSet::new();
    let mut cut = Vec::new();
    for name in names {
        if !seen.insert(name.clone()) {
            continue;
        }
        let shown = shown_in_cells(font, name, letters, cells);
        if shown != *name {
            cut.push((name.clone(), font.width(name), shown));
        }
    }
    (!cut.is_empty()).then(|| Cut {
        place: place.to_string(),
        cells,
        names: cut,
    })
}

/// What the battle shows of `text`: its first `letters`, and of those the
/// ones whose advances add up to `cells` cells.
fn shown_in_cells(font: &Font, text: &str, letters: usize, cells: usize) -> String {
    let mut width = 0;
    text.chars()
        .take(letters)
        .take_while(|&c| {
            width += font.advance(c);
            width <= 8 * cells
        })
        .collect()
}

/// The battle's busiest lists as the text layer composes them, with the
/// widest texts the cartridge can put in each place at once: what they ask
/// of its pool of pairs of tiles —see `rm2k_snes_text::cells`—. The rows
/// are the console's: the description on top and the list in the band
/// below the scene, which is all the screen shows while a list is open. An
/// upper bound, since what shows at once is never all the widest.
struct BusiestLists<'a> {
    font: &'a Font,
    /// The skill list's columns, by the digits of the game's costs.
    skills: screen::ListColumns,
}

/// Where a run starts inside its cell: the text layer's, `SCR_TEXT_X` of
/// `rm2k-snes-screens`, which the battle shares.
const TEXT_X: usize = 1;

/// A row: its runs, `(x, text, colour)`.
type Row = Vec<(usize, String, usize)>;

impl BusiestLists<'_> {
    /// A run from cell `col`, where the console starts one.
    fn at(col: i64, text: &str) -> (usize, String, usize) {
        (col as usize * 8 + TEXT_X, text.to_string(), 0)
    }

    /// A list of two columns as the band shows it: per row, each column's
    /// cursor, name, mark —the dash or the colon— and number.
    fn two_columns(names: &[String], mark: &str, columns: screen::ListColumns) -> Vec<Row> {
        let per_row = screen::BA_SKILL_COLUMNS as usize;
        names
            .chunks(per_row)
            .take(screen::BA_SKILL_ROWS as usize)
            .map(|chunk| {
                let mut row = Row::new();
                for (c, name) in chunk.iter().enumerate() {
                    let x0 = c as i64 * screen::BA_SKILL_COLUMN_DX;
                    row.push(Self::at(x0 + screen::BA_SKILL_NAME_COL, name));
                    row.push(Self::at(x0 + columns.mark_col, mark));
                    row.push(Self::at(
                        x0 + columns.number_col,
                        &"9".repeat(columns.digits),
                    ));
                }
                row
            })
            .collect()
    }

    /// An actor's skill list: the widest description, and its widest
    /// skills in the two columns with their costs.
    fn skill_list(&self, skills: &[(String, String)]) -> usize {
        let mut names: Vec<String> = skills
            .iter()
            .map(|(n, _)| shown_in_cells(self.font, n, WHOLE, self.skills.name_cells))
            .collect();
        names.sort_by_key(|n| std::cmp::Reverse(self.font.width(n)));
        let description = skills
            .iter()
            .map(|(_, d)| shown_in_cells(self.font, d, WHOLE, screen::BA_HELP_WIDTH))
            .max_by_key(|d| self.font.width(d))
            .unwrap_or_default();
        // Two lines of it, which is what the converter's split can give: an
        // upper bound.
        let mut rows: Vec<Row> = vec![
            vec![Self::at(screen::BA_SKILL_DESC_COL, &description)],
            vec![Self::at(screen::BA_SKILL_DESC_COL, &description)],
        ];
        rows.extend(Self::two_columns(&names, "-", self.skills));
        cells::pairs(self.font, rows.iter().map(Vec::as_slice))
    }

    /// The item list, with the widest items the battle can use and their
    /// counts, under the two lines of a description as wide as the band.
    fn item_list(&self, usable: &[String], name_width: usize) -> usize {
        let mut names: Vec<String> = usable
            .iter()
            .map(|n| shown_in_cells(self.font, n, name_width, BA_ITEM_COLUMNS.name_cells))
            .collect();
        names.sort_by_key(|n| std::cmp::Reverse(self.font.width(n)));
        let wide = "W".repeat(screen::BA_HELP_WIDTH);
        let mut rows: Vec<Row> = vec![
            vec![Self::at(screen::BA_HELP_COL, &wide)],
            vec![Self::at(screen::BA_HELP_COL, &wide)],
        ];
        rows.extend(Self::two_columns(&names, ":", BA_ITEM_COLUMNS));
        cells::pairs(self.font, rows.iter().map(Vec::as_slice))
    }
}
