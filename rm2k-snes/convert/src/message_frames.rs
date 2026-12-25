//! The frames a game draws around its messages with pictures, made the
//! message window.
//!
//! A game that wants a window RM2k does not have sets `MessageOptions` to a
//! transparent one and shows a picture where the window would be —a frame,
//! or a frame and its fill, one over the other—, writes over it and erases
//! it. On the console a picture that size is a whole background: the map
//! went black behind it, or it was not drawn. The message window is the one
//! thing of that size the console draws over the map, and it is drawn from
//! a picture already, so here **the frame becomes one more of the windows
//! the cartridge switches between** —see `systems.rs`—: no VRAM, no
//! palette, every map. taro's, on 2026-12-16, with the rule below, which
//! Cardón measured: the task `a-message-s-pictures-drawn-over-the-map`.
//!
//! **The rule knows no game.** Over every page of the game, every way through
//! its commands —its branches, its loops, its labels: `paths.rs`— and the
//! common events it calls inside it, a picture is a frame if,
//! while a message shows with the window transparent,
//!
//! * it is up at a place that is constants, on the screen and not the map,
//!   at its size;
//! * what it draws —without its transparent colour— is inside the
//!   rectangle the window takes at the position `MessageOptions` asked for,
//!   give or take [`MARGIN`] pixels;
//! * and covers [`FRAME_PERCENT`] of it or more. One that covers less is a
//!   portrait or a caption, and stays a picture.
//!
//! **On doubt it stays a picture, and the build says so**: one that slides
//! into its place, one shown in variables or not at its size, a command that
//! shows it over different pictures each time. And the project can say no
//! to one by its name, `[graphics] not_message_frames`.
//!
//! What is found is written over the game's commands, in a dump of the
//! cartridge's own —as `start.rs` does with the debug map's start—, so
//! every stage reads a game whose message has a window and not a picture:
//!
//! * the `ShowPicture` is a `ChangeSystemGraphics` whose System is a
//!   [`FRAME_PREFIX`], the window's position it is at and the pictures'
//!   names, which the event compiler turns into the switch to that window;
//! * the `ErasePicture` is one with the bare prefix, back to none;
//! * a `MovePicture` of it —a fade— is the `Wait` it made, if it made one.
//!
//! What RM2k keeps apart the runtime does too: `MessageOptions` says
//! whether the window is transparent and where it goes, and the frame
//! whether there is one and where; a transparent window where the frame is
//! is the frame's, and one elsewhere is bare, as it always was. See
//! `runtime/window_system.s`.
//!
//! **And the portraits beside the text**, which are the same walk: a picture
//! where a blank face keeps the text away. What is one, and what is done
//! with it on a map that has no room for its pictures, is [`portraits`]'.

pub mod portraits;

use crate::fail::Result;
use crate::game::Command;
use crate::paths::next_of;
use crate::pictures::Cropped;
use ditto::dump::Dump;
use ditto::schema;
use rm2k_render::picture::{read_rm2k, read_unkeyed};
use rm2k_snes_events::codes::*;
use rm2k_snes_events::game::FRAME_PREFIX;
use rm2k_snes_screens::request::FramePicture;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// RM2k's screen across, and its message window's height.
const WIDTH: i64 = 320;
const HEIGHT: i64 = 80;
/// How far past the window's rectangle a frame may reach, in pixels: Alter
/// Aila's stands four to the right of it, Desert Nightmare's two above.
const MARGIN: i64 = 12;
/// How much of the window's rectangle a frame covers, at least, per cent. In
/// the games it was measured on the frames cover 52 and more, the portraits
/// 20 at most, and the one thing in between is a box half as wide as Ib's
/// others, 36, shown on one map.
const FRAME_PERCENT: i64 = 40;

/// A picture as a command puts it on the screen: what makes two
/// `ShowPicture`s the same frame.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Placed {
    /// In lowercase, as RM2k finds a file.
    name: String,
    /// Its corner on RM2k's screen.
    x: i64,
    y: i64,
    /// Whether index 0 is drawn as transparent.
    transparent: bool,
}

/// What is up under a number.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Up {
    placed: Placed,
    /// The `ShowPicture` that put it up.
    by: (List, usize),
    /// Why it cannot be a frame wherever it is, if it cannot.
    never: Option<&'static str>,
}

/// Where a message is found: a map, or a common event nothing called.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Map(i32),
    Common(i32),
}

/// A list of commands: a common event's, or a page's, by the map's id and
/// the places of the event and the page in its JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum List {
    Common(i32),
    Page(i32, usize, usize),
}

/// The message window and the pictures as a page leaves them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct State {
    bare: bool,
    /// The top of the rectangle the window takes: 0, 80 or 160.
    top: i64,
    up: BTreeMap<i32, Up>,
    /// The last command that showed or erased one: the one that leaves the
    /// window the next message shows in.
    last: Option<(List, usize)>,
    /// The face the messages have, if it is one that draws nothing.
    blank: Option<portraits::Blank>,
    /// Whether the face on the console is a portrait's, and not the game's
    /// own; and whether it is not the one it should be. Only while the
    /// portraits are being turned: see [`portraits`].
    lent: bool,
    owed: bool,
}

impl State {
    fn new() -> State {
        State {
            bare: false,
            top: 2 * HEIGHT,
            up: BTreeMap::new(),
            last: None,
            blank: None,
            lent: false,
            owed: false,
        }
    }
}

/// The calls a walk already followed from where it started: a common event
/// reached again with the window and the pictures as they were does what it
/// did, and leaves them as it left them, in each way through it. Without it a game whose common
/// events call each other is walked forever, Vampires Dawn's.
type Followed = BTreeMap<(i32, State), BTreeSet<State>>;

/// One window made out of frames: the pictures up at once, the lowest
/// number first, which is the one RM2k draws below.
type Pile = Vec<Placed>;

/// A window of the cartridge's drawn from a game's pictures.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameWindow {
    /// Its pictures' names, which the commands name it by: see
    /// [`FRAME_PREFIX`].
    pub name: String,
    pub pictures: Vec<FramePicture>,
}

/// What the rule found in a game.
#[derive(Debug, Clone, Default)]
pub struct Frames {
    pub windows: Vec<FrameWindow>,
    /// The portraits, and the maps where they are faces.
    pub portraits: portraits::Portraits,
    /// What the build's log says about it.
    pub says: Vec<String>,
}

/// What the first walk notes about each picture up during a message.
#[derive(Debug, Default)]
struct Seen {
    /// The frames, with where a message shows in each.
    frames: BTreeMap<Placed, BTreeSet<Place>>,
    /// The commands that put them up for one: the same picture shown
    /// anywhere else, with no transparent message after, stays a picture.
    by: BTreeSet<(List, usize)>,
    /// And why one is not to be taken after all.
    refused: BTreeMap<Placed, &'static str>,
    /// The ones that cover too little, by name: the most one covers, and
    /// where.
    small: BTreeMap<String, (i64, BTreeSet<Place>)>,
    /// The portraits, and whether the face they stand for is the right one.
    portraits: BTreeMap<Placed, bool>,
}

/// What the second walk notes about each command that names a picture.
#[derive(Debug, Default, Clone)]
struct At {
    /// The frames up after it, in each way it is reached.
    after: BTreeSet<Pile>,
    /// And the ones a message shows in with no other shown or erased since. A
    /// frame that goes up before its fill is alone only until the fill does.
    said: BTreeSet<Pile>,
    /// Whether its number held a frame, or another picture, when it ran.
    frame: bool,
    other: bool,
}

#[derive(Debug, Default)]
struct Reached {
    /// The piles a message shows in.
    windows: BTreeMap<Pile, BTreeSet<Place>>,
    at: BTreeMap<(List, usize), At>,
}

/// The rectangle a picture draws on, in its own pixels.
type Box4 = (i64, i64, i64, i64);

struct Finder<'a> {
    game_dir: &'a Path,
    commons: BTreeMap<i32, Vec<Command>>,
    pages: Vec<(List, Vec<Command>)>,
    /// The id of each event, by its map and its place in the map's JSON.
    event_ids: BTreeMap<(i32, usize), i32>,
    /// The picture numbers each list shows, itself or by what it calls.
    shows: BTreeMap<List, BTreeSet<i32>>,
    /// The numbers the walk looks at: see [`Finder::walk`].
    watched: BTreeSet<i32>,
    /// Where each list's commands go on to, of the ones walked.
    next: HashMap<List, Rc<[Vec<usize>]>>,
    /// What each picture draws on: its size and the box of its opaque
    /// pixels, by name and whether index 0 is transparent.
    boxes: HashMap<(String, bool), Option<(i64, i64, Box4)>>,
    /// Whether each face of a FaceSet draws nothing, by its name and index.
    blanks: HashMap<(String, i32), bool>,
    /// The portraits being turned into faces: none in the walks that look.
    turning: portraits::Turning,
}

impl Finder<'_> {
    fn drawn(&mut self, name: &str, transparent: bool) -> Option<(i64, i64, Box4)> {
        let key = (name.to_lowercase(), transparent);
        if let Some(known) = self.boxes.get(&key) {
            return *known;
        }
        let found = crate::pictures::path_of(self.game_dir, name).and_then(|path| {
            let read = if transparent {
                read_rm2k(&path)
            } else {
                read_unkeyed(&path)
            };
            let picture = read.ok()?;
            let (w, h) = (picture.width, picture.height);
            let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
            for (at, p) in picture.rgba.chunks_exact(4).enumerate() {
                if p[3] != 0 {
                    let (x, y) = (at % w, at / w);
                    (x0, y0) = (x0.min(x), y0.min(y));
                    (x1, y1) = (x1.max(x + 1), y1.max(y + 1));
                }
            }
            (x0 < x1).then_some((
                w as i64,
                h as i64,
                (x0 as i64, y0 as i64, x1 as i64, y1 as i64),
            ))
        });
        self.boxes.insert(key, found);
        found
    }

    /// What a `ShowPicture` puts up, if its picture is the game's.
    fn shown(&mut self, c: &Command, by: (List, usize)) -> Option<Up> {
        let p = |k: usize| c.parameters.get(k).copied().unwrap_or(0);
        let transparent = p(7) == 1;
        let (w, h, _) = self.drawn(&c.string, transparent)?;
        let never = if p(1) != 0 {
            Some("its place is in variables")
        } else if p(4) != 0 {
            Some("it moves with the map")
        } else if c.parameters.len() > 5 && p(5) != 100 {
            Some("it is not shown at its size")
        } else {
            None
        };
        let (x, y) = if p(1) != 0 {
            // Wherever the variables say: as if it were on the window's
            // middle, only to know whether its size is a frame's.
            (0, 0)
        } else {
            (p(2) as i64 - w / 2, p(3) as i64 - h / 2)
        };
        Some(Up {
            placed: Placed {
                name: c.string.to_lowercase(),
                x,
                y,
                transparent,
            },
            by,
            never,
        })
    }

    /// How much of the window at `top` a picture covers, per cent, if what
    /// it draws is inside it.
    fn covers(&mut self, p: &Placed, top: i64) -> Option<i64> {
        let (_, _, (x0, y0, x1, y1)) = self.drawn(&p.name, p.transparent)?;
        let (x0, y0, x1, y1) = (x0 + p.x, y0 + p.y - top, x1 + p.x, y1 + p.y - top);
        if x0 < -MARGIN || x1 > WIDTH + MARGIN || y0 < -MARGIN || y1 > HEIGHT + MARGIN {
            return None;
        }
        let area = (x1.min(WIDTH) - x0.max(0)) * (y1.min(HEIGHT) - y0.max(0));
        Some(100 * area / (WIDTH * HEIGHT))
    }

    /// The picture numbers each list shows, with those of the common events
    /// it calls.
    fn numbers(&self) -> BTreeMap<List, BTreeSet<i32>> {
        let lists = || {
            let commons = self.commons.iter();
            let commons = commons.map(|(&id, c)| (List::Common(id), c));
            self.pages.iter().map(|(l, c)| (*l, c)).chain(commons)
        };
        let mut out: BTreeMap<List, BTreeSet<i32>> = BTreeMap::new();
        for (list, commands) in lists() {
            let shows = commands.iter().filter(|c| c.code == SHOW_PICTURE);
            let numbers = shows.map(|c| c.parameters.first().copied().unwrap_or(0));
            out.insert(list, numbers.collect());
        }
        // Until a round adds none: they can call each other.
        let mut more = true;
        while std::mem::take(&mut more) {
            for (list, commands) in lists() {
                for c in commands {
                    let (CALL_EVENT, [0, id, ..]) = (c.code, c.parameters.as_slice()) else {
                        continue;
                    };
                    let called = out.get(&List::Common(*id)).cloned().unwrap_or_default();
                    let own = out.entry(list).or_default();
                    let before = own.len();
                    own.extend(called);
                    more |= own.len() > before;
                }
            }
        }
        out
    }

    /// Every page with the common events it calls inside it, and then every
    /// common event on its own, **looking only at the pictures of those
    /// `numbers`**: a list that shows none of them has nothing to say.
    fn walk(&mut self, numbers: &BTreeSet<i32>, note: &mut dyn FnMut(&mut Self, Step)) {
        let pages = std::mem::take(&mut self.pages);
        let commons = std::mem::take(&mut self.commons);
        self.watched = numbers.clone();
        let of_pages = pages.iter().map(|(l, c)| (*l, c));
        let of_commons = commons.iter().map(|(&id, c)| (List::Common(id), c));
        for (list, commands) in of_pages.chain(of_commons) {
            if self.shows[&list].is_disjoint(numbers) {
                continue;
            }
            let place = match list {
                List::Page(map, ..) => Place::Map(map),
                List::Common(id) => Place::Common(id),
            };
            let followed = &mut Followed::new();
            self.list(
                list,
                commands,
                &commons,
                State::new(),
                followed,
                place,
                note,
                true,
            );
        }
        self.pages = pages;
        self.commons = commons;
    }

    /// Every way through a list from `state`, and every state it can end in.
    /// **Each side of a branch starts from what was up before it**, and what
    /// comes after is walked once for each state a side leaves: the window's
    /// place and the pictures go together, so they are not mixed.
    #[allow(clippy::too_many_arguments)]
    fn list(
        &mut self,
        list: List,
        commands: &[Command],
        commons: &BTreeMap<i32, Vec<Command>>,
        state: State,
        followed: &mut Followed,
        place: Place,
        note: &mut dyn FnMut(&mut Self, Step),
        page: bool,
    ) -> BTreeSet<State> {
        let next = self.next.entry(list);
        let next = next.or_insert_with(|| next_of(commands).into()).clone();
        let mut seen: Vec<BTreeSet<State>> = vec![BTreeSet::new(); commands.len() + 1];
        let mut left = BTreeSet::from([(0, state)]);
        while let Some((i, state)) = left.pop_first() {
            if !seen[i].insert(state.clone()) || i == commands.len() {
                continue;
            }
            let after = self.step(list, commands, i, commons, state, followed, place, note);
            for mut state in after {
                // The page itself is what is written over, and not the bodies
                // it calls, which other maps call too: what one of those
                // leaves owed is paid after the call.
                if page && std::mem::take(&mut state.owed) {
                    let face = self.turning.face_now(&mut state);
                    let at = (list, i);
                    note(self, Step::Face { at, face });
                }
                left.extend(next[i].iter().map(|&k| (k, state.clone())));
            }
        }
        seen.pop().unwrap_or_default()
    }

    /// One command, and the states it can leave: more than one only after a
    /// call.
    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        list: List,
        commands: &[Command],
        i: usize,
        commons: &BTreeMap<i32, Vec<Command>>,
        mut state: State,
        followed: &mut Followed,
        place: Place,
        note: &mut dyn FnMut(&mut Self, Step),
    ) -> BTreeSet<State> {
        let c = &commands[i];
        let p = |k: usize| c.parameters.get(k).copied().unwrap_or(0);
        let at = (list, i);
        match c.code {
            MESSAGE_OPTIONS => {
                state.bare = p(0) != 0;
                state.top = HEIGHT * i64::from(p(1).clamp(0, 2));
            }
            CHANGE_FACE_GRAPHIC => {
                state.blank = self.blank(c);
                self.turning.face_changed(&mut state);
            }
            SHOW_PICTURE | MOVE_PICTURE | ERASE_PICTURE if !self.watched.contains(&p(0)) => {}
            SHOW_PICTURE => {
                let before = state.up.remove(&p(0));
                state.last = Some(at);
                if !after_a_window(commands, i) {
                    if let Some(up) = self.shown(c, at) {
                        state.up.insert(p(0), up);
                    }
                }
                self.turning
                    .picture_changed(p(0), before.as_ref(), &mut state);
                let state = &state;
                note(self, Step::Picture { at, before, state });
            }
            MOVE_PICTURE => {
                let before = state.up.get(&p(0)).cloned();
                if let Some(up) = &before {
                    let size = self.drawn(&up.placed.name, up.placed.transparent);
                    let (w, h, _) = size.unwrap_or_default();
                    let to = (p(2) as i64 - w / 2, p(3) as i64 - h / 2);
                    let stays = p(1) == 0
                        && to == (up.placed.x, up.placed.y)
                        && (c.parameters.len() <= 5 || p(5) == 100);
                    if !stays {
                        let mut moved = up.clone();
                        (moved.placed.x, moved.placed.y) = to;
                        moved.never = moved.never.or(Some("it moves to its place"));
                        state.up.insert(p(0), moved);
                    }
                }
                self.turning
                    .picture_changed(p(0), before.as_ref(), &mut state);
                let state = &state;
                note(self, Step::Picture { at, before, state });
            }
            ERASE_PICTURE => {
                let before = state.up.remove(&p(0));
                state.last = Some(at);
                self.turning
                    .picture_changed(p(0), before.as_ref(), &mut state);
                let state = &state;
                note(self, Step::Picture { at, before, state });
            }
            SHOW_MESSAGE | SHOW_CHOICE | INPUT_NUMBER => {
                let state = &state;
                note(self, Step::Message { place, state });
            }
            // RM2k erases the pictures on a map change.
            TELEPORT | RECALL_TO_LOCATION => {
                state.up.clear();
                state.owed = state.lent;
            }
            CALL_EVENT if p(0) == 0 => {
                if let Some(body) = commons.get(&p(1)) {
                    let call = (p(1), state.clone());
                    if let Some(left) = followed.get(&call) {
                        return left.clone();
                    }
                    // One that calls itself is followed no further in it.
                    followed.insert(call.clone(), BTreeSet::from([state.clone()]));
                    let called = List::Common(p(1));
                    let left =
                        self.list(called, body, commons, state, followed, place, note, false);
                    followed.insert(call, left.clone());
                    return left;
                }
            }
            _ => {}
        }
        BTreeSet::from([state])
    }

    /// The first walk: which pictures are frames.
    fn look(&mut self) -> Seen {
        let mut seen = Seen::default();
        // A number at a time: what is asked of a picture does not depend on
        // the others, and all at once is every way they can be up together.
        let numbers: BTreeSet<i32> = self.shows.values().flatten().copied().collect();
        for number in numbers {
            self.look_at(number, &mut seen);
        }
        seen
    }

    fn look_at(&mut self, number: i32, seen: &mut Seen) {
        self.walk(&BTreeSet::from([number]), &mut |finder, step| {
            let Step::Message { place, state } = step else {
                return;
            };
            if !state.bare {
                return;
            }
            for up in state.up.values() {
                let placed = &up.placed;
                let top = match up.never {
                    Some("its place is in variables") => placed.y,
                    _ => state.top,
                };
                match finder.covers(placed, top) {
                    Some(n) if n >= FRAME_PERCENT => {
                        seen.frames.entry(placed.clone()).or_default().insert(place);
                        seen.by.insert(up.by);
                        if let Some(why) = up.never {
                            seen.refused.entry(placed.clone()).or_insert(why);
                        }
                    }
                    Some(_) if finder.beside_the_text(up, state) => {
                        let right = state.blank.as_ref().is_some_and(|b| b.right);
                        seen.portraits.insert(placed.clone(), right);
                    }
                    Some(n) => {
                        let small = seen.small.entry(placed.name.clone()).or_default();
                        small.0 = small.0.max(n);
                        small.1.insert(place);
                    }
                    None => {}
                }
            }
        });
    }

    /// The second: with the frames known, which are up at each message and
    /// after each command.
    fn reach(&mut self, frames: &BTreeSet<Placed>, by: &BTreeSet<(List, usize)>) -> Reached {
        let mut out = Reached::default();
        let is = |u: &Up| u.never.is_none() && frames.contains(&u.placed) && by.contains(&u.by);
        let shows = by.iter().map(|&(list, i)| &self.commands(list)[i]);
        let numbers = shows.map(|c| c.parameters.first().copied().unwrap_or(0));
        self.walk(&numbers.collect(), &mut |finder, step| match step {
            Step::Message { place, state } => {
                let pile: Pile = state
                    .up
                    .values()
                    .filter(|u| is(u) && window_top(finder, &u.placed) == state.top)
                    .map(|u| u.placed.clone())
                    .collect();
                if state.bare && !pile.is_empty() {
                    if let Some(last) = state.last {
                        out.at.entry(last).or_default().said.insert(pile.clone());
                    }
                    out.windows.entry(pile).or_default().insert(place);
                }
            }
            Step::Picture { at, before, state } => {
                // Those at one of the window's positions: where the one just
                // shown is, or the last of those left.
                let shown = state.up.values().find(|u| u.by == at);
                let last = shown.or(state.up.values().rfind(|u| is(u)));
                let top = last.map(|u| window_top(finder, &u.placed));
                let pile: Pile = state
                    .up
                    .values()
                    .filter(|u| is(u) && Some(window_top(finder, &u.placed)) == top)
                    .map(|u| u.placed.clone())
                    .collect();
                let seen = out.at.entry(at).or_default();
                seen.after.insert(pile);
                if let Some(before) = before {
                    if is(&before) {
                        seen.frame = true;
                    } else {
                        seen.other = true;
                    }
                }
            }
            Step::Face { .. } => {}
        });
        out
    }
}

/// What a walk meets.
enum Step<'s> {
    Message {
        place: Place,
        state: &'s State,
    },
    /// A command that names a picture: what its number held before it, and
    /// everything after.
    Picture {
        at: (List, usize),
        before: Option<Up>,
        state: &'s State,
    },
    /// The face the messages should have after a page's command, which is not
    /// the one they have: see [`portraits`].
    Face {
        at: (List, usize),
        face: portraits::Face,
    },
}

/// Whether the `ShowPicture` at `i` is right after an `@window` comment,
/// which takes its place: see `windows` in rm2k-snes-events.
fn after_a_window(commands: &[Command], i: usize) -> bool {
    comment_before(commands, i).is_some_and(|c| {
        commands[c]
            .string
            .starts_with(rm2k_snes_events::windows::SHOW)
    })
}

/// Where the comment whose lines end right before command `i` starts.
fn comment_before(commands: &[Command], i: usize) -> Option<usize> {
    let mut k = i;
    while k > 0 && commands[k - 1].code == COMMENT_2 {
        k -= 1;
    }
    (k > 0 && commands[k - 1].code == COMMENT).then(|| k - 1)
}

fn places(where_: &BTreeSet<Place>) -> String {
    let maps: Vec<String> = where_
        .iter()
        .filter_map(|w| match w {
            Place::Map(m) => Some(m.to_string()),
            Place::Common(_) => None,
        })
        .collect();
    if maps.is_empty() {
        let commons: Vec<String> = where_
            .iter()
            .map(|w| match w {
                Place::Map(n) | Place::Common(n) => n.to_string(),
            })
            .collect();
        return format!("in common events {}", commons.join(" "));
    }
    let s = if maps.len() == 1 { "" } else { "s" };
    format!("on {} map{s}: {}", maps.len(), maps.join(" "))
}

/// A game's commands, in its own JSON.
fn commands_of(list: &Value) -> Result<Vec<Command>> {
    let raw: Vec<schema::EventCommand> = match list {
        Value::Null => Vec::new(),
        list => serde_json::from_value(list.clone())
            .map_err(|e| crate::fail::Stop::new(format!("a list of commands: {e}")))?,
    };
    Ok(raw.iter().map(Command::from_dump).collect())
}

/// The frames of the game in the dump at `dump`, and the dump to read it
/// from: one of its own below `into`, with the commands rewritten, or `dump`
/// itself if it has nothing to write. `left_out` is `[graphics]
/// not_message_frames`, and `as_faces` the maps whose portraits are faces:
/// none until the conversion has asked which of them do not fit.
pub fn find(
    dump: &Path,
    game_dir: &Path,
    cropped: &Cropped,
    left_out: &[String],
    as_faces: &BTreeSet<i32>,
    into: &Path,
) -> Result<(PathBuf, Frames)> {
    let game = Dump::open(dump)?;
    let mut commonevents: Value = game.section("commonevents")?;
    let mut commons = BTreeMap::new();
    for c in commonevents.as_array().into_iter().flatten() {
        let id = c["id"].as_i64().unwrap_or(0) as i32;
        commons.insert(id, commands_of(&c["event_commands"])?);
    }
    let mut pages = Vec::new();
    let mut event_ids = BTreeMap::new();
    for path in game.map_files()? {
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string());
        let id = stem.as_deref().and_then(|s| s.strip_prefix("Map"));
        let Some(id) = id.and_then(|n| n.parse::<i32>().ok()) else {
            continue;
        };
        let map = game.map_json(id as u32)?;
        for (e, event) in map["events"].as_array().into_iter().flatten().enumerate() {
            event_ids.insert((id, e), event["id"].as_i64().unwrap_or(0) as i32);
            for (p, page) in event["pages"].as_array().into_iter().flatten().enumerate() {
                pages.push((List::Page(id, e, p), commands_of(&page["event_commands"])?));
            }
        }
    }
    let mut finder = Finder {
        game_dir,
        commons,
        pages,
        event_ids,
        shows: BTreeMap::new(),
        watched: BTreeSet::new(),
        next: HashMap::new(),
        boxes: HashMap::new(),
        blanks: HashMap::new(),
        turning: Default::default(),
    };
    finder.shows = finder.numbers();
    let mut seen = finder.look();
    for placed in seen.frames.keys() {
        if left_out.iter().any(|n| n.to_lowercase() == placed.name) {
            let why = "[graphics] not_message_frames names it";
            seen.refused.insert(placed.clone(), why);
        } else if cropped.for_console(&placed.name) || cropped.of(&placed.name).is_some() {
            let why = "the project says how it is drawn";
            seen.refused.insert(placed.clone(), why);
        }
    }

    // The frames, less the ones a command shows over different pictures
    // each time: the runtime has one window for each command.
    let (mut reached, mut frames);
    loop {
        frames = seen
            .frames
            .keys()
            .filter(|p| !seen.refused.contains_key(p))
            .cloned()
            .collect::<BTreeSet<Placed>>();
        reached = finder.reach(&frames, &seen.by);
        let mut unclear: BTreeSet<Placed> = BTreeSet::new();
        for (&(list, i), at) in &reached.at {
            let commands = finder.commands(list);
            if commands[i].code != SHOW_PICTURE {
                continue;
            }
            if at.said.len() > 1 && seen.by.contains(&(list, i)) {
                unclear.extend(at.said.iter().flatten().cloned());
            }
        }
        if unclear.is_empty() {
            break;
        }
        for p in unclear {
            seen.refused
                .insert(p, "a command shows it over different pictures each time");
        }
    }

    let mut out = Frames::default();
    // Each pile's window and its name, the same pictures at another place of
    // the window's told apart by a number.
    let mut named: BTreeMap<Pile, String> = BTreeMap::new();
    for (pile, at) in &reached.windows {
        let tops: Vec<i64> = pile.iter().map(|p| window_top(&mut finder, p)).collect();
        let position = tops.first().map_or(2, |top| top / HEIGHT);
        let command = |name: &str| format!("{FRAME_PREFIX}{position}:{name}");
        let pictures: Vec<FramePicture> = pile
            .iter()
            .zip(&tops)
            .map(|(p, top)| FramePicture {
                path: crate::pictures::path_of(game_dir, &p.name).unwrap_or_default(),
                x: p.x,
                y: p.y - top,
                transparent: p.transparent,
            })
            .collect();
        let quoted: Vec<String> = pile.iter().map(|p| format!("'{}'", p.name)).collect();
        out.says.push(format!(
            "  message frames: {} {} the message window at the {}, {}",
            quoted.join(" under "),
            if pile.len() == 1 { "is" } else { "are" },
            ["top", "middle", "bottom"][position as usize],
            places(at)
        ));
        if let Some(same) = out.windows.iter().find(|w| w.pictures == pictures) {
            named.insert(pile.clone(), command(&same.name));
            continue;
        }
        let names: Vec<&str> = pile.iter().map(|p| p.name.as_str()).collect();
        let base = names.join("+");
        let mut name = base.clone();
        let mut n = 1;
        while out.windows.iter().any(|w| w.name == name) {
            n += 1;
            name = format!("{base}#{n}");
        }
        named.insert(pile.clone(), command(&name));
        out.windows.push(FrameWindow { name, pictures });
    }
    for (placed, why) in &seen.refused {
        if let Some(at) = seen.frames.get(placed) {
            out.says.push(format!(
                "  message frames: '{}' looks like a message's frame and stays a picture, {why}; {}",
                placed.name,
                places(at)
            ));
        }
    }
    // The small ones, together: a game's portraits are dozens.
    let taken: BTreeSet<&str> = seen.frames.keys().map(|p| p.name.as_str()).collect();
    let small: Vec<(&String, &(i64, BTreeSet<Place>))> = seen
        .small
        .iter()
        .filter(|(name, _)| !taken.contains(name.as_str()))
        .filter(|(name, _)| !seen.portraits.keys().any(|p| p.name == **name))
        .collect();
    if !small.is_empty() {
        let each: Vec<String> = small
            .iter()
            .map(|(name, (n, at))| {
                let maps = at.iter().filter(|w| matches!(w, Place::Map(_))).count();
                format!("'{name}' {n} % on {maps}")
            })
            .collect();
        out.says.push(format!(
            "  message frames: under {FRAME_PERCENT} % of a transparent window, so not its frame, stay \
             pictures —how much each covers, and on how many maps—: {}",
            each.join(", ")
        ));
    }
    out.portraits = finder.portraits(&seen.portraits, as_faces);
    out.says.extend(out.portraits.says());
    if out.windows.is_empty() && out.portraits.as_faces.is_empty() {
        return Ok((dump.to_path_buf(), out));
    }

    let (mut edits, elsewhere) = finder.edits(&frames, &seen.by, &reached, &named);
    out.says.extend(elsewhere);
    finder.turn(&seen.portraits, as_faces, &mut edits);
    let mut maps: BTreeMap<i32, Value> = BTreeMap::new();
    for (list, commands) in edits {
        match list {
            List::Common(id) => {
                let all = commonevents.as_array_mut().into_iter().flatten();
                for c in all.filter(|c| c["id"].as_i64() == Some(i64::from(id))) {
                    rewrite(&mut c["event_commands"], &commands);
                }
            }
            List::Page(id, e, p) => {
                let map = match maps.entry(id) {
                    std::collections::btree_map::Entry::Occupied(o) => o.into_mut(),
                    std::collections::btree_map::Entry::Vacant(v) => {
                        v.insert(game.map_json(id as u32)?)
                    }
                };
                rewrite(
                    &mut map["events"][e]["pages"][p]["event_commands"],
                    &commands,
                );
            }
        }
    }
    let target = written(dump, &game, &commonevents, &maps, into)?;
    Ok((target, out))
}

/// What a list's command is turned into: what goes before it, what goes in
/// its place, if it does not stay, and what goes after it.
#[derive(Debug, Default, Clone)]
struct Edit {
    before: Option<Value>,
    instead: Option<Value>,
    after: Option<Value>,
}

impl Finder<'_> {
    fn commands(&self, list: List) -> &[Command] {
        match list {
            List::Common(id) => &self.commons[&id],
            page => {
                let at = self
                    .pages
                    .binary_search_by(|(l, _)| l.cmp(&page))
                    .expect("a page the walk went through");
                &self.pages[at].1
            }
        }
    }

    /// Each list's edits, by the command's place in it; and a line for each
    /// frame some command shows with no message for it, which stays there.
    fn edits(
        &mut self,
        frames: &BTreeSet<Placed>,
        by: &BTreeSet<(List, usize)>,
        reached: &Reached,
        named: &BTreeMap<Pile, String>,
    ) -> (BTreeMap<List, BTreeMap<usize, Edit>>, Vec<String>) {
        // The numbers frames are shown under, and which of them show
        // nothing else in the whole game.
        let lists: Vec<(List, Vec<Command>)> = self
            .pages
            .iter()
            .cloned()
            .chain(
                self.commons
                    .iter()
                    .map(|(&id, c)| (List::Common(id), c.clone())),
            )
            .collect();
        let mut numbers: BTreeSet<i32> = BTreeSet::new();
        let mut shared: BTreeSet<i32> = BTreeSet::new();
        let mut is_frame: BTreeSet<(List, usize)> = BTreeSet::new();
        let mut elsewhere: BTreeMap<String, BTreeSet<Place>> = BTreeMap::new();
        for (list, commands) in &lists {
            for (i, c) in commands.iter().enumerate() {
                if c.code != SHOW_PICTURE {
                    continue;
                }
                let number = c.parameters.first().copied().unwrap_or(0);
                let at = (*list, i);
                let up = self.shown(c, at).filter(|_| !after_a_window(commands, i));
                let frame = up.filter(|u| u.never.is_none() && frames.contains(&u.placed));
                match frame {
                    Some(_) if by.contains(&at) => {
                        numbers.insert(number);
                        is_frame.insert(at);
                    }
                    frame => {
                        shared.insert(number);
                        if let Some(up) = frame {
                            let place = match *list {
                                List::Common(id) => Place::Common(id),
                                List::Page(map, ..) => Place::Map(map),
                            };
                            elsewhere.entry(up.placed.name).or_default().insert(place);
                        }
                    }
                }
            }
        }
        let none = At::default();
        let mut out: BTreeMap<List, BTreeMap<usize, Edit>> = BTreeMap::new();
        for (list, commands) in &lists {
            for (i, c) in commands.iter().enumerate() {
                let number = c.parameters.first().copied().unwrap_or(0);
                if !numbers.contains(&number) {
                    continue;
                }
                let only_frames = !shared.contains(&number);
                let at = reached.at.get(&(*list, i)).unwrap_or(&none);
                let piles = if at.said.is_empty() {
                    &at.after
                } else {
                    &at.said
                };
                let to: BTreeSet<&String> = piles.iter().filter_map(|p| named.get(p)).collect();
                let window = |name: &str| json!({"code": "ChangeSystemGraphics", "indent": c.indent, "string": name, "parameters": []});
                // Where no one window follows there is none: after an erase,
                // and after a frame's fill, whose frame comes next.
                let next = match to.iter().next() {
                    Some(name) if to.len() == 1 => window(name),
                    _ => window(FRAME_PREFIX),
                };
                let nothing =
                    json!({"code": "Comment", "indent": c.indent, "string": "", "parameters": []});
                let edit = match c.code {
                    SHOW_PICTURE if is_frame.contains(&(*list, i)) => Edit {
                        instead: Some(if to.is_empty() { nothing } else { next }),
                        ..Edit::default()
                    },
                    // Another picture where a frame may be up.
                    SHOW_PICTURE if at.frame => {
                        // Before the `@window` that takes its place, if one
                        // does: the two go together.
                        let first = comment_before(commands, i).unwrap_or(i);
                        let edits = out.entry(*list).or_default();
                        edits.entry(first).or_default().before = Some(next);
                        continue;
                    }
                    ERASE_PICTURE if only_frames => Edit {
                        instead: Some(next),
                        ..Edit::default()
                    },
                    ERASE_PICTURE if at.frame || !at.other => Edit {
                        before: Some(next),
                        ..Edit::default()
                    },
                    // A fade, in or out: the time it made the page wait.
                    MOVE_PICTURE if only_frames || (at.frame && !at.other) => Edit {
                        instead: Some(time_of(c)),
                        ..Edit::default()
                    },
                    _ => continue,
                };
                out.entry(*list).or_default().insert(i, edit);
            }
        }
        let says = elsewhere
            .iter()
            .map(|(name, at)| {
                format!(
                    "  message frames: '{name}' stays a picture where no transparent message follows it, {}",
                    places(at)
                )
            })
            .collect();
        (out, says)
    }
}

/// What is left of a `MovePicture` with no picture to move: the wait it
/// made, or nothing.
fn time_of(c: &Command) -> Value {
    let p = |k: usize| c.parameters.get(k).copied().unwrap_or(0);
    if p(15) != 0 && p(14) > 0 {
        json!({"code": "Wait", "indent": c.indent, "string": "", "parameters": [p(14)]})
    } else {
        json!({"code": "Comment", "indent": c.indent, "string": "", "parameters": []})
    }
}

/// The top of the window position a frame is at.
fn window_top(finder: &mut Finder, p: &Placed) -> i64 {
    [0, HEIGHT, 2 * HEIGHT]
        .into_iter()
        .find(|&t| finder.covers(p, t).is_some_and(|n| n >= FRAME_PERCENT))
        .unwrap_or(2 * HEIGHT)
}

fn rewrite(list: &mut Value, edits: &BTreeMap<usize, Edit>) {
    let Some(commands) = list.as_array_mut() else {
        return;
    };
    let mut out = Vec::with_capacity(commands.len() + edits.len());
    for (i, c) in std::mem::take(commands).into_iter().enumerate() {
        let edit = edits.get(&i).cloned().unwrap_or_default();
        out.extend(edit.before);
        out.push(edit.instead.unwrap_or(c));
        out.extend(edit.after);
    }
    *commands = out;
}

/// The dump at `dump` with those common events and maps, as a directory of
/// its own below `into` named by what it changes and by which files it has:
/// as `start::with_start`, made once and by a rename.
fn written(
    dump: &Path,
    game: &Dump,
    commonevents: &Value,
    maps: &BTreeMap<i32, Value>,
    into: &Path,
) -> Result<PathBuf> {
    let mut parts: Vec<Vec<u8>> = vec![
        b"message frames".to_vec(),
        dump.to_string_lossy().as_bytes().to_vec(),
        commonevents.to_string().into_bytes(),
    ];
    for (id, map) in maps {
        parts.push(id.to_string().into_bytes());
        parts.push(map.to_string().into_bytes());
    }
    // The rest is a link a file, and not one to its folder, where one of the
    // folder's is written: so a map added to the game since is in none, and
    // the dump of before would not have it.
    for folder in ["", "db", "maps"] {
        let folder = dump.join(folder);
        let entries = std::fs::read_dir(&folder).map_err(|e| crate::fail::io(&folder, e))?;
        let mut names: Vec<String> = entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        parts.push(names.join("\n").into_bytes());
    }
    let key = rm2k_project::cache::key(&parts);
    let target = into.join(format!("frames-{}", &key[..16]));
    if target.is_dir() {
        return Ok(target);
    }
    let aside = rm2k_project::cache::aside(&target);
    let _ = std::fs::remove_dir_all(&aside);
    let maps: Vec<(u32, &Value)> = maps.iter().map(|(&id, m)| (id as u32, m)).collect();
    game.with_changes(&[("commonevents", commonevents)], None, &maps, &aside)?;
    if std::fs::rename(&aside, &target).is_err() {
        let _ = std::fs::remove_dir_all(&aside);
        if !target.is_dir() {
            crate::stop!(
                "{}: could not make the dump with the messages' frames",
                target.display()
            );
        }
    }
    Ok(target)
}
