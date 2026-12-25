//! The portraits a game draws beside its messages with pictures, and what
//! becomes of them where the map has no room for its pictures: the face the
//! message shows.
//!
//! A portrait that fits stays what it is, a picture of its size at its place;
//! on the maps where it does not fit it was not drawn at all. taro's, on
//! 2026-12-21, in the task `a-message-s-pictures-drawn-over-the-map`: the
//! original where it can be, and a `ShowMessage` with a face where it
//! cannot.
//!
//! **What a portrait is, the game says**: it is a picture where the face
//! would be. A message whose face is one that draws nothing —a blank square
//! of a FaceSet— has it for one thing, to keep the text away from there; so
//! while such a message shows, with the window transparent, a picture is its
//! portrait if
//!
//! * it is up at a constant place of the screen, at its size, inside the
//!   window's rectangle, and is not its frame: what the frames ask;
//! * what it draws covers the whole square where RM2k would draw that face,
//! * and does not reach the text.
//!
//! No size, no share of the window and no name: where RM2k draws a face and
//! where it starts the text are RM2k's. A game that shows a real face, or
//! that makes the room with spaces, says nothing of the kind, and its
//! pictures stay pictures.
//!
//! **Whether it fits is not asked here.** The conversion asks its own answer,
//! once the maps are made —`undrawn_portraits` in `convert.rs`—, and if on
//! some map a portrait is not drawn it starts again with that map in the
//! list: every portrait of the map is a face then, so that no conversation
//! has both. The portraits a common event nothing calls shows —one that
//! starts on its own, on whatever map— are of no map, and stay pictures.
//!
//! **What is written**, in the map's pages: each `ShowPicture` of a portrait
//! is a `ChangeFaceGraphic` whose FaceSet is the picture —see
//! [`rm2k_snes_screens::faces::portrait_name`]—, and where the picture would
//! go the game's own face comes back: after its `ErasePicture`, after the
//! call to a common event that erases it, after a teleport. A command that
//! sets the blank face again under a portrait is followed by the
//! portrait's.

use super::{time_of, Edit, Finder, List, Placed, State, Step, Up, WIDTH};
use crate::game::Command;
use rm2k_rules::faceset::FACE;
use rm2k_snes_events::codes::*;
use rm2k_snes_screens::faces::portrait_name;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Where RM2k draws a message's face, from its window's corner, and how far
/// from the face the text stays: `Window_Message`'s, easyrpg.
const FACE_AT: i64 = 16;
const FACE_MARGIN: i64 = 16;

/// A face that draws nothing, as the command that sets it names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Blank {
    name: String,
    parameters: Vec<i32>,
    /// Whether it is at the right edge of the window.
    pub(super) right: bool,
}

/// The face a message should have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Face {
    /// A portrait, and whether it goes at the right.
    Portrait(Placed, bool),
    /// The game's own: a blank one, or none.
    Own(Option<Blank>),
}

/// The portraits of a game's messages.
#[derive(Debug, Clone, Default)]
pub struct Portraits {
    /// Each map's, as the numbers and names its pages show them by, and the
    /// ids of its events that do.
    pub maps: BTreeMap<i32, BTreeMap<(i32, String), BTreeSet<i32>>>,
    /// The ones of the common events, by theirs: they stay pictures.
    pub commons: BTreeMap<i32, BTreeSet<String>>,
    /// The maps where they are faces.
    pub as_faces: BTreeSet<i32>,
}

impl Portraits {
    /// The build log's lines.
    pub(super) fn says(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.maps.is_empty() && self.commons.is_empty() {
            return out;
        }
        let list = |maps: &mut dyn Iterator<Item = &i32>| {
            maps.map(i32::to_string).collect::<Vec<_>>().join(" ")
        };
        let names: BTreeSet<&String> = self
            .maps
            .values()
            .flat_map(|m| m.keys().map(|(_, name)| name))
            .chain(self.commons.values().flatten())
            .collect();
        let names: Vec<String> = names.iter().map(|n| format!("'{n}'")).collect();
        out.push(format!(
            "  message portraits: {} picture(s) where a blank face keeps the text away, on {} map(s): {}",
            names.len(),
            self.maps.len(),
            names.join(", ")
        ));
        let (faces, pictures): (Vec<&i32>, Vec<&i32>) =
            self.maps.keys().partition(|m| self.as_faces.contains(m));
        out.push(format!(
            "  message portraits: pictures on {} map(s): {}; the message's face on {}, with no room for them: {}",
            pictures.len(),
            list(&mut pictures.into_iter()),
            faces.len(),
            list(&mut faces.into_iter())
        ));
        if !self.commons.is_empty() {
            out.push(format!(
                "  message portraits: common events {} show some, on no map of their own: pictures",
                list(&mut self.commons.keys())
            ));
        }
        out
    }
}

/// What the walk that turns them carries.
#[derive(Debug, Default)]
pub(super) struct Turning {
    /// The portraits, and whether each goes at the right. None in the other
    /// walks.
    portraits: BTreeMap<Placed, bool>,
    /// The picture numbers they are shown under.
    numbers: BTreeSet<i32>,
}

impl Turning {
    fn up<'s>(&self, state: &'s State) -> Option<(&'s Placed, bool)> {
        let mut up = state.up.values().rev();
        up.find_map(|u| Some((&u.placed, *self.portraits.get(&u.placed)?)))
    }

    /// The game set a face: the console has that one now, and not a
    /// portrait's.
    pub(super) fn face_changed(&self, state: &mut State) {
        state.lent = false;
        state.owed = state.blank.is_some() && self.up(state).is_some();
    }

    /// A command put `number` up, moved it or took it down.
    pub(super) fn picture_changed(&self, number: i32, before: Option<&Up>, state: &mut State) {
        if !self.numbers.contains(&number) {
            return;
        }
        let after = state.up.get(&number);
        let shown = after.is_some_and(|u| self.portraits.contains_key(&u.placed));
        // One that fades where it is, is the same.
        let same = shown && before.map(|u| (&u.placed, u.by)) == after.map(|u| (&u.placed, u.by));
        if !same && (shown || state.lent) {
            state.owed = true;
        }
    }

    /// The face the messages should have, which they have from here on.
    pub(super) fn face_now(&self, state: &mut State) -> Face {
        // A branch's other side is walked after it: once a portrait's face
        // is given, every command that takes one away gives the game's
        // back, also where this walk has already seen it go.
        match self.up(state).map(|(p, right)| (p.clone(), right)) {
            Some((placed, right)) => {
                state.lent = true;
                Face::Portrait(placed, right)
            }
            None => Face::Own(state.blank.clone()),
        }
    }
}

impl Finder<'_> {
    /// The face a `ChangeFaceGraphic` sets, if it is the game's and draws
    /// nothing.
    pub(super) fn blank(&mut self, c: &Command) -> Option<Blank> {
        if c.string.is_empty() {
            return None;
        }
        let index = c.parameters.first().copied().unwrap_or(0);
        let game_dir = self.game_dir;
        let blank = *self
            .blanks
            .entry((c.string.to_lowercase(), index))
            .or_insert_with(|| {
                let set = rm2k_render::source::find_resource(
                    &[game_dir.to_path_buf()],
                    "FaceSet",
                    &c.string,
                )
                .and_then(|path| rm2k_render::picture::read_rm2k(&path).ok());
                set.is_some_and(|set| {
                    let face = rm2k_render::face::face(&set, index);
                    face.rgba.chunks_exact(4).all(|p| p[3] == 0)
                })
            });
        blank.then(|| Blank {
            name: c.string.clone(),
            parameters: c.parameters.clone(),
            right: c.parameters.get(1).copied().unwrap_or(0) != 0,
        })
    }

    /// Whether a picture that is up during a message with the window
    /// transparent, inside its rectangle, is where its face goes: it covers
    /// the face's square and does not reach the text.
    pub(super) fn beside_the_text(&mut self, up: &Up, state: &State) -> bool {
        let Some(blank) = state.blank.as_ref().filter(|_| up.never.is_none()) else {
            return false;
        };
        let placed = &up.placed;
        let Some((_, _, (x0, y0, x1, y1))) = self.drawn(&placed.name, placed.transparent) else {
            return false;
        };
        let (x0, x1) = (x0 + placed.x, x1 + placed.x);
        let (y0, y1) = (y0 + placed.y - state.top, y1 + placed.y - state.top);
        let face = i64::from(FACE);
        let square = if blank.right {
            WIDTH - FACE_AT - face
        } else {
            FACE_AT
        };
        let clear_of_the_text = if blank.right {
            x0 >= square - FACE_MARGIN
        } else {
            x1 <= square + face + FACE_MARGIN
        };
        clear_of_the_text
            && x0 <= square
            && x1 >= square + face
            && y0 <= FACE_AT
            && y1 >= FACE_AT + face
    }

    /// Where the portraits are shown, page by page. **Every `ShowPicture` of
    /// one is one**, also where the walk sees no message after it: a branch,
    /// a label or a message of a body called later is not something it
    /// follows, and one line without its face among others that have it is
    /// what is not wanted.
    pub(super) fn portraits(
        &mut self,
        portraits: &BTreeMap<Placed, bool>,
        as_faces: &BTreeSet<i32>,
    ) -> Portraits {
        let mut out = Portraits::default();
        let pages = std::mem::take(&mut self.pages);
        let commons = std::mem::take(&mut self.commons);
        let lists = pages
            .iter()
            .map(|(l, c)| (*l, c))
            .chain(commons.iter().map(|(&id, c)| (List::Common(id), c)));
        for (list, commands) in lists {
            for (i, c) in commands.iter().enumerate() {
                if c.code != SHOW_PICTURE {
                    continue;
                }
                let Some(up) = self.shown(c, (list, i)) else {
                    continue;
                };
                if up.never.is_some() || !portraits.contains_key(&up.placed) {
                    continue;
                }
                let number = c.parameters.first().copied().unwrap_or(0);
                match list {
                    List::Page(map, event, _) => {
                        let on_map = out.maps.entry(map).or_default();
                        let events = on_map.entry((number, up.placed.name)).or_default();
                        events.insert(self.event_ids[&(map, event)]);
                    }
                    List::Common(id) => {
                        out.commons.entry(id).or_default().insert(up.placed.name);
                    }
                }
            }
        }
        self.pages = pages;
        self.commons = commons;
        let maps = out.maps.keys().copied();
        out.as_faces = maps.filter(|m| as_faces.contains(m)).collect();
        out
    }

    /// The edits that make the portraits of the maps of `as_faces` faces,
    /// over the frames'.
    pub(super) fn turn(
        &mut self,
        portraits: &BTreeMap<Placed, bool>,
        as_faces: &BTreeSet<i32>,
        edits: &mut BTreeMap<List, BTreeMap<usize, Edit>>,
    ) {
        if as_faces.is_empty() || portraits.is_empty() {
            return;
        }
        let mut numbers = BTreeSet::new();
        let commons = self.commons.values();
        for commands in self.pages.iter().map(|(_, c)| c).chain(commons) {
            let shows = commands.iter().filter(|c| c.code == SHOW_PICTURE);
            numbers.extend(
                shows
                    .filter(|c| {
                        let name = c.string.to_lowercase();
                        portraits.keys().any(|p| p.name == name)
                    })
                    .map(|c| c.parameters.first().copied().unwrap_or(0)),
            );
        }
        self.turning = Turning {
            portraits: portraits.clone(),
            numbers: numbers.clone(),
        };
        let mut faces: Vec<((List, usize), Face)> = Vec::new();
        let mut moves: BTreeMap<(List, usize), bool> = BTreeMap::new();
        self.walk(&numbers, &mut |_, step| match step {
            Step::Face { at, face } => faces.push((at, face)),
            Step::Picture {
                at,
                before: Some(before),
                ..
            } => {
                let of_a_portrait = portraits.contains_key(&before.placed);
                *moves.entry(at).or_insert(true) &= of_a_portrait;
            }
            _ => {}
        });
        self.turning = Turning::default();
        let turned = |list: List| matches!(list, List::Page(map, ..) if as_faces.contains(&map));
        for ((list, i), face) in faces.into_iter().filter(|((l, _), _)| turned(*l)) {
            let c = &self.commands(list)[i];
            let is_portrait = c.code == SHOW_PICTURE
                && matches!(&face, Face::Portrait(p, _) if p.name == c.string.to_lowercase());
            let command = face.command(c.indent);
            let edit = edits.entry(list).or_default().entry(i).or_default();
            if is_portrait {
                edit.instead = Some(command);
            } else {
                edit.after = Some(command);
            }
        }
        for ((list, i), only) in moves.into_iter().filter(|((l, _), _)| turned(*l)) {
            let c = &self.commands(list)[i];
            if c.code == MOVE_PICTURE && only {
                let instead = Some(time_of(c));
                let edit = edits.entry(list).or_default().entry(i).or_default();
                edit.instead = instead;
            }
        }
    }
}

impl Face {
    fn command(&self, indent: i32) -> Value {
        let (name, parameters) = match self {
            Face::Portrait(p, right) => (
                portrait_name(&p.name, p.transparent),
                vec![0, i32::from(*right), 0],
            ),
            Face::Own(Some(blank)) => (blank.name.clone(), blank.parameters.clone()),
            Face::Own(None) => (String::new(), vec![0, 0, 0]),
        };
        json!({"code": "ChangeFaceGraphic", "indent": indent, "string": name, "parameters": parameters})
    }
}
