//! The transparencies the console cannot draw, for the report: which
//! `ShowPicture` and `MovePicture` ask for one it rounds, and which fades
//! pass through its three steps. See [`crate::losses`].
//!
//! RM2k draws a picture at any transparency from 0 to 100. The console
//! draws a small one as objects, and has three: opaque, half —its colour
//! math's one half— and not drawn. Where each starts is the runtime's:
//! `PIC_HALF` in picture.s and `PIC_HIDDEN` in picture_far.s, and the same
//! for the map's veil. One drawn as a band of BG2 —band.s— has two, with no
//! half. A big picture is not here: it fades for real, by its palette, over
//! black.
//!
//! Nothing here changes what is compiled.

use crate::codes::*;
use crate::commons::callees;
use crate::compile::{instructions, picture_key};
use crate::game::{Command, Game};
use crate::registry::{Pictures, HALF_TRANSPARENT};
use rm2k_snes_bytecode::events::{OP_PICTURE, OP_PICTURE_MOVE, OP_VEIL};
use std::collections::{BTreeMap, BTreeSet};

/// The transparency from which the console does not draw a picture:
/// `PIC_HIDDEN` in the runtime's picture_far.s.
const HIDDEN: i32 = 76;

/// The kind of a `ShowPicture`, or of where a `MovePicture` ends, at a
/// transparency other than 0, 50 and 100.
pub const ROUNDED: &str = "picture-transparency-rounded";
/// And of a `MovePicture` that changes the transparency over time.
pub const FADE: &str = "picture-fade-in-steps";

/// What the console draws a small picture with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plane {
    /// Objects, or BG2 mixed with the map for a veil: with a half.
    Mixed,
    /// A band of BG2: without one.
    Band,
}

impl Plane {
    /// The one of the picture `cmd` shows, or, for a move, of the ones
    /// `pictures` has under its number. None is none.
    pub fn of(cmd: &Command, pictures: Option<&Pictures>) -> Option<Plane> {
        let (pictures, &n) = (pictures?, cmd.parameters.first()?);
        let key = picture_key(cmd);
        let band = pictures.bands.iter().any(|&image| {
            let (shown, _) = &pictures.table[image as usize];
            match &key {
                Some(key) => shown == key,
                None => shown.number == n,
            }
        });
        Some(if band { Plane::Band } else { Plane::Mixed })
    }

    /// How it draws a picture at `transparency`.
    fn drawn(self, transparency: i32) -> &'static str {
        match transparency {
            t if t >= HIDDEN => "hidden",
            t if t >= HALF_TRANSPARENT && self == Plane::Mixed => "half transparent",
            _ => "opaque",
        }
    }

    /// Whether it draws `transparency` as RM2k does.
    fn exact(self, transparency: i32) -> bool {
        matches!(transparency, 0 | 100) || (transparency == 50 && self == Plane::Mixed)
    }
}

/// What the page last gave a picture's number: its transparency, the
/// `ShowPicture` that put it up, if it was this page, and its name.
#[derive(Debug, Clone, PartialEq)]
pub struct Given {
    transparency: i32,
    shown: Option<(usize, String)>,
}

impl Given {
    /// The place in the page of the `ShowPicture` that put it up.
    pub fn shown(&self) -> Option<usize> {
        self.shown.as_ref().map(|(at, _)| *at)
    }
}

type Numbers = BTreeMap<i32, Given>;

/// A block of the page being walked: the indent of its header, what was
/// given when it opened, and at the end of each of its arms.
struct Block {
    indent: i32,
    before: Numbers,
    arms: Vec<Numbers>,
    /// Whether an `else` covers the case no other arm does.
    covered: bool,
}

/// What each `MovePicture` of `commands`, by its place, starts from: what
/// the page last gave its number before it. One that is not here starts
/// from a transparency the page does not say: another page or a caller gave
/// it, or it depends on the way taken to it —the arms of a branch that give
/// different ones, a loop's second turn, a label—.
pub fn starts(game: &Game, commands: &[Command]) -> BTreeMap<usize, Given> {
    let mut out = BTreeMap::new();
    let mut now = Numbers::new();
    let mut blocks: Vec<Block> = Vec::new();
    for (i, c) in commands.iter().enumerate() {
        let opens = commands.get(i + 1).is_some_and(|n| n.indent > c.indent);
        // Out of a block's arm, at the header of another or at its end.
        while let Some(block) = blocks.last_mut().filter(|b| b.indent >= c.indent) {
            block.arms.push(std::mem::take(&mut now));
            block.covered |= c.code == COND_ELSE;
            if opens && block.indent == c.indent {
                now = block.before.clone();
                break;
            }
            now = after(blocks.pop().expect("it was the last"));
        }
        let of_a_block = blocks.last().is_some_and(|b| b.indent == c.indent);
        if opens && !of_a_block {
            if c.code == LOOP {
                // A second turn starts from what the first one left.
                let body = commands[i + 1..]
                    .iter()
                    .take_while(|b| b.indent > c.indent)
                    .cloned()
                    .collect::<Vec<_>>();
                forget(&mut now, &body, game);
            }
            blocks.push(Block {
                indent: c.indent,
                before: now.clone(),
                arms: Vec::new(),
                covered: false,
            });
        }
        let p = &c.parameters;
        match (c.code, p.first()) {
            (SHOW_PICTURE, Some(&n)) if p.len() > 6 => {
                let given = Given {
                    transparency: p[6],
                    shown: Some((i, c.string.clone())),
                };
                now.insert(n, given);
            }
            (MOVE_PICTURE, Some(&n)) if p.len() > 6 => {
                let before = now.remove(&n);
                let shown = before.as_ref().and_then(|g| g.shown.clone());
                out.extend(before.map(|g| (i, g)));
                let given = Given {
                    transparency: p[6],
                    shown,
                };
                now.insert(n, given);
            }
            (ERASE_PICTURE, Some(n)) => {
                now.remove(n);
            }
            (CALL_EVENT, _) => forget(&mut now, std::slice::from_ref(c), game),
            (LABEL | TELEPORT | RECALL_TO_LOCATION, _) => now.clear(),
            _ => {}
        }
    }
    out
}

/// What is sure after `block`: what its arms agree on, and, unless one of
/// them always runs, what was there before too.
fn after(block: Block) -> Numbers {
    let ways = block
        .arms
        .iter()
        .chain((!block.covered).then_some(&block.before));
    let mut out: Option<Numbers> = None;
    for way in ways {
        match &mut out {
            None => out = Some(way.clone()),
            Some(sure) => sure.retain(|n, given| way.get(n) == Some(given)),
        }
    }
    out.unwrap_or_default()
}

/// Takes from `now` the numbers `commands`, or a common event they call,
/// give a transparency to. A call to a page of the map may give any.
fn forget(now: &mut Numbers, commands: &[Command], game: &Game) {
    let mut seen = BTreeSet::new();
    let mut pending: Vec<&[Command]> = vec![commands];
    while let Some(list) = pending.pop() {
        for c in list {
            match c.code {
                SHOW_PICTURE | MOVE_PICTURE | ERASE_PICTURE => {
                    if let Some(n) = c.parameters.first() {
                        now.remove(n);
                    }
                }
                CALL_EVENT if c.parameters.first() != Some(&0) => now.clear(),
                _ => {}
            }
        }
        for n in callees(game, list) {
            if seen.insert(n) {
                pending.push(&game.common_events[&n].commands);
            }
        }
    }
}

/// What the console does with less in `cmd`, a `ShowPicture` or a
/// `MovePicture` of a picture it draws with `plane`, as `(kind, text,
/// name)`. `start` is the command's in [`starts`].
pub fn lost(
    cmd: &Command,
    plane: Plane,
    start: Option<&Given>,
) -> Vec<(&'static str, String, Option<String>)> {
    let p = &cmd.parameters;
    let (Some(&n), Some(&end)) = (p.first(), p.get(6)) else {
        return Vec::new();
    };
    let shown = start.and_then(|g| g.shown.as_ref());
    let name = match cmd.code {
        SHOW_PICTURE => Some(cmd.string.clone()),
        _ => shown.map(|(_, name)| name.clone()),
    };
    let picture = match &name {
        Some(name) => format!("picture {n} {name:?}"),
        None => format!("picture {n}"),
    };
    let mut out = Vec::new();
    if !plane.exact(end) {
        let how = plane.drawn(end);
        out.push((
            ROUNDED,
            format!("{picture} at transparency {end} is drawn {how}"),
            name.clone(),
        ));
    }
    let tenths = p.get(14).copied().unwrap_or(0);
    if cmd.code != MOVE_PICTURE || tenths <= 0 {
        return out;
    }
    let seconds = f64::from(tenths) / 10.0;
    let text = match start.map(|g| g.transparency) {
        Some(from) if from == end => return out,
        Some(from) => {
            let mut steps: Vec<&str> = [from, (from + end) / 2, end]
                .map(|t| plane.drawn(t))
                .to_vec();
            steps.dedup();
            format!(
                "{picture} fades from transparency {from} to {end} in {seconds} s, and is drawn {}",
                steps.join(", then ")
            )
        }
        None => format!(
            "{picture} goes to transparency {end}, {}, in {seconds} s, from one the page does not say: if it is another, it jumps there by steps",
            plane.drawn(end)
        ),
    };
    out.push((FADE, text, name));
    out
}

/// Whether `code` shows or moves a picture the console draws in its three
/// steps: one of objects, or the map's veil.
pub fn small(code: &[u8]) -> bool {
    instructions(code).any(|at| matches!(code[at], OP_PICTURE | OP_PICTURE_MOVE | OP_VEIL))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::CommonEvent;

    fn c(code: i32, indent: i32, parameters: &[i32]) -> Command {
        Command::new(code, indent, "", parameters.to_vec())
    }

    fn show(indent: i32, n: i32, transparency: i32) -> Command {
        let p = vec![n, 0, 160, 120, 0, 100, transparency, 1, 100, 100, 100, 100];
        Command::new(SHOW_PICTURE, indent, "Rec", p)
    }

    fn fade(indent: i32, n: i32, transparency: i32, tenths: i32) -> Command {
        let p = [
            n,
            0,
            160,
            120,
            0,
            100,
            transparency,
            0,
            100,
            100,
            100,
            100,
            0,
            0,
            tenths,
            0,
        ];
        c(MOVE_PICTURE, indent, &p)
    }

    fn from(commands: &[Command]) -> Vec<(usize, i32)> {
        starts(&Game::default(), commands)
            .into_iter()
            .map(|(i, g)| (i, g.transparency))
            .collect()
    }

    #[test]
    fn a_move_starts_from_what_the_page_last_gave() {
        let page = [show(0, 1, 100), fade(0, 1, 0, 30), fade(0, 1, 100, 5)];
        assert_eq!(from(&page), [(1, 100), (2, 0)]);
        // Another number, or one taken down, says nothing.
        let page = [
            show(0, 2, 100),
            fade(0, 1, 0, 30),
            c(ERASE_PICTURE, 0, &[2]),
            fade(0, 2, 0, 30),
        ];
        assert_eq!(from(&page), []);
    }

    /// Inside a branch what was before it holds in each arm; after it, only
    /// what every way there agrees on.
    #[test]
    fn after_a_branch_only_what_every_way_agrees_on() {
        let branch = |one: i32, other: i32| {
            vec![
                show(0, 1, 100),
                c(COND_BRANCH, 0, &[0, 1, 0, 0, 0, 1]),
                fade(1, 1, one, 10),
                c(END, 1, &[]),
                c(COND_ELSE, 0, &[]),
                fade(1, 1, other, 10),
                c(END, 1, &[]),
                c(COND_END, 0, &[]),
                fade(0, 1, 100, 10),
            ]
        };
        assert_eq!(from(&branch(0, 50)), [(2, 100), (5, 100)]);
        assert_eq!(from(&branch(0, 0)), [(2, 100), (5, 100), (8, 0)]);
        // Without an else, the way around it counts.
        let mut page = branch(0, 0);
        page.drain(4..7);
        assert_eq!(from(&page), [(2, 100)]);
    }

    #[test]
    fn a_loop_a_label_and_a_call_may_have_given_another() {
        let turn = [
            show(0, 1, 100),
            show(0, 2, 100),
            c(LOOP, 0, &[]),
            fade(1, 1, 0, 10),
            fade(1, 2, 100, 10),
            fade(1, 1, 100, 10),
            c(END, 1, &[]),
            c(END_LOOP, 0, &[]),
        ];
        assert_eq!(from(&turn), [(5, 0)]);
        let label = [show(0, 1, 100), c(LABEL, 0, &[1]), fade(0, 1, 0, 10)];
        assert_eq!(from(&label), []);
        let mut game = Game::default();
        let common = |commands| CommonEvent {
            trigger: 5,
            switch_flag: false,
            switch_id: 1,
            commands,
        };
        let call = |n| c(CALL_EVENT, 0, &[0, n, 0]);
        game.common_events.insert(3, common(vec![call(4)]));
        game.common_events.insert(4, common(vec![fade(0, 1, 0, 0)]));
        let page = [
            show(0, 1, 100),
            show(0, 2, 100),
            call(3),
            fade(0, 1, 0, 10),
            fade(0, 2, 0, 10),
        ];
        let found: Vec<usize> = starts(&game, &page).into_keys().collect();
        assert_eq!(found, [4]);
    }

    fn kinds(cmd: &Command, start: Option<i32>) -> Vec<(&'static str, String)> {
        let start = start.map(|transparency| Given {
            transparency,
            shown: Some((0, "Rec".into())),
        });
        lost(cmd, Plane::Mixed, start.as_ref())
            .into_iter()
            .map(|(kind, text, _)| (kind, text))
            .collect()
    }

    #[test]
    fn a_steady_transparency_is_rounded() {
        for (asked, how) in [
            (1, "opaque"),
            (24, "opaque"),
            (25, "half transparent"),
            (75, "half transparent"),
            (76, "hidden"),
        ] {
            let text = format!("picture 1 \"Rec\" at transparency {asked} is drawn {how}");
            assert_eq!(kinds(&show(0, 1, asked), None), [(ROUNDED, text)]);
        }
        for exact in [0, 50, 100] {
            assert_eq!(kinds(&show(0, 1, exact), None), []);
        }
    }

    #[test]
    fn a_fade_is_one_between_exact_ends_too() {
        let text = "picture 1 \"Rec\" fades from transparency 100 to 0 in 3 s, and is drawn \
                    hidden, then half transparent, then opaque";
        let found = kinds(&fade(0, 1, 0, 30), Some(100));
        assert_eq!(found, [(FADE, text.to_string())]);
        // At once, or without changing it, it is not one.
        assert_eq!(kinds(&fade(0, 1, 0, 0), Some(100)), []);
        assert_eq!(kinds(&fade(0, 1, 100, 30), Some(100)), []);
        // One that ends where the console rounds is both.
        let both: Vec<&str> = kinds(&fade(0, 1, 30, 5), Some(0))
            .into_iter()
            .map(|(kind, _)| kind)
            .collect();
        assert_eq!(both, [ROUNDED, FADE]);
        // And one from nobody knows where says so.
        let found = kinds(&fade(0, 1, 0, 30), None);
        assert_eq!(found[0].0, FADE);
        assert!(found[0].1.contains("from one the page does not say"));
    }

    /// A band has no half: 50 % is opaque, and a fade jumps once.
    #[test]
    fn a_band_is_whole_or_not_there() {
        let found = lost(&show(0, 1, 50), Plane::Band, None);
        assert_eq!(
            found[0].1,
            "picture 1 \"Rec\" at transparency 50 is drawn opaque"
        );
        let start = Given {
            transparency: 100,
            shown: None,
        };
        let found = lost(&fade(0, 1, 0, 30), Plane::Band, Some(&start));
        assert!(found[0].1.ends_with("is drawn hidden, then opaque"));
    }
}
