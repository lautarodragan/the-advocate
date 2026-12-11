//! **A picture whose zoom changes is shown at one size**: the one it is
//! seen best at.
//!
//! The console draws a picture at the size it was converted at —a small
//! one is a block of sprites, a big one a background layer— and zooms none
//! of the small ones; a big one only shrinks, in mode 7, if there is room
//! for a texture. So a `ShowPicture` at 1 % followed by a `MovePicture` to
//! 300 % —an opening's logo that grows out of a point— was a picture never
//! seen: shown at 1 %, a transparent pixel, and moved to a zoom the console
//! does not do. Since 2026-12-11 such a picture is shown, still, at **the
//! size it is seen best at**, and every move of it keeps that size: its
//! fade, its tone and its slide are done, its growth is not. The book's
//! `divergences/pictures-that-grow-are-shown-at-one-size.md` says what is
//! lost; growing by frames is the research `pictures-that-grow-by-frames`.
//!
//! **Seen best** is where the picture is most opaque times most of its
//! size, a size counted only up to what fits RM2k's screen: past it, what
//! is seen is a part of the picture, not more of it. Its time line is
//! played as RM2k plays it —each `MovePicture` from wherever the picture
//! is, in a straight line, cut short by the next; a `Wait`, or a move that
//! waits, lets time go by—, and of the moments that tie the one it rests
//! at longest, and of those the last.
//! That is the size a growing picture settles at, and not where its last
//! move leaves it, because what games do last is often to blow the picture
//! up as it fades out: The Way's opening logo grows from 1 % for six
//! seconds and is then taken to 1000 % fading in three tenths, and at 1000
//! % it is a few letters.
//!
//! **Only when it grows, or is shown over 100 %**: a picture that only
//! shrinks from a size the console draws is left as it was, its moves at
//! another size not done but by a big picture with a texture, which
//! shrinks it as RM2k does. One shown over 100 % was not shown at all
//! until the console enlarged pictures, and its moves keep its size even
//! if that is where it is seen best: a move to another size is not done,
//! and one that takes it to nothing would leave it up for good.
//!
//! **Within one list of commands**, from the `ShowPicture` to the next
//! `ShowPicture` or `ErasePicture` of its number, in the order they are
//! written: a move on another page or behind a branch not taken is counted
//! as if it ran. A move of the number on another page, at another size, is
//! still not done.

use crate::codes::{ERASE_PICTURE, MOVE_PICTURE, SHOW_PICTURE, WAIT};
use crate::compile::{FRAMES_PER_TENTH, PICTURE_ZOOM_MAX};
use ditto::schema;

/// RM2k's screen, which a picture fits in or not.
const RM_SCREEN: (f64, f64) = (320.0, 240.0);

/// The longest a `MovePicture` or a `Wait` lasts, in tenths: what
/// EasyRPG clamps a move to, as `picture_wait` does.
const TENTHS_MAX: i32 = 10000;

/// `raw` with the zoom of each picture that grows settled: see the module.
/// `size` is the size of a picture's file by its name, if the game has it.
pub fn settled(
    raw: &[schema::EventCommand],
    size: &dyn Fn(&str) -> Option<(i64, i64)>,
) -> Vec<schema::EventCommand> {
    let mut out = raw.to_vec();
    for show in 0..out.len() {
        if out[show].code.to_i32() != SHOW_PICTURE || out[show].parameters.len() < 7 {
            continue;
        }
        let number = out[show].parameters[0];
        let span = span(&out, show, number);
        let shown = out[show].parameters[5];
        let fit = size(&out[show].string).map_or(100.0, |(w, h)| {
            100.0 * (RM_SCREEN.0 / w.max(1) as f64).min(RM_SCREEN.1 / h.max(1) as f64)
        });
        let best = seen_best(&out, show, &span, fit);
        if !(1..=PICTURE_ZOOM_MAX).contains(&best) || (best <= shown && shown <= 100) {
            continue;
        }
        out[show].parameters[5] = best;
        for &i in &span {
            let is_move = out[i].code.to_i32() == MOVE_PICTURE;
            let p = &mut out[i].parameters;
            if is_move && p.len() >= 7 {
                // A move to nothing is the picture gone: at this size,
                // fading out.
                if p[5] <= 0 {
                    p[6] = 100;
                }
                p[5] = best;
            }
        }
    }
    out
}

/// The commands after `show` that act on its picture before another
/// `ShowPicture` or an `ErasePicture` of `number`: its moves, and the
/// waits that let time go by between them. A move that waits lets it go
/// by too.
fn span(raw: &[schema::EventCommand], show: usize, number: i32) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, c) in raw.iter().enumerate().skip(show + 1) {
        let code = c.code.to_i32();
        let ours = c.parameters.first() == Some(&number);
        match code {
            SHOW_PICTURE | ERASE_PICTURE if ours => break,
            MOVE_PICTURE if ours => out.push(i),
            WAIT => out.push(i),
            _ => {}
        }
    }
    out
}

/// Where a picture is at a moment of its time line: its zoom, in percent,
/// and how opaque it is, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct State {
    zoom: f64,
    opaque: f64,
}

/// A move under way: from where, to where, from when and for how long, in
/// frames.
#[derive(Clone, Copy, Debug)]
struct Move {
    from: State,
    to: State,
    start: f64,
    frames: f64,
}

impl Move {
    fn at(&self, t: f64) -> State {
        let k = if self.frames <= 0.0 {
            1.0
        } else {
            ((t - self.start) / self.frames).clamp(0.0, 1.0)
        };
        State {
            zoom: self.from.zoom + (self.to.zoom - self.from.zoom) * k,
            opaque: self.from.opaque + (self.to.opaque - self.from.opaque) * k,
        }
    }

    fn end(&self) -> f64 {
        self.start + self.frames.max(0.0)
    }
}

/// The zoom, rounded, at the moment the picture of `show` is seen best —see
/// the module—, its time line played through `span`.
fn seen_best(raw: &[schema::EventCommand], show: usize, span: &[usize], fit: f64) -> i32 {
    let p = &raw[show].parameters;
    let number = p[0];
    let still = State {
        zoom: f64::from(p[5]),
        opaque: opacity(p[6]),
    };
    let seen = |s: State| s.opaque * s.zoom.clamp(0.0, fit);
    // (how well it is seen, how long it rests there, its zoom): of the
    // moments that tie, the one it rests at longest, and of those the last.
    // A picture that fits RM2k's screen whole and is then blown up, opaque,
    // ties all the way: Desert Nightmare's `Hausszene2`, map 170, 100 % for
    // three seconds and taken to 450 % in five, is seen at 100 %.
    let mut best = (seen(still), 0.0, still.zoom);
    let mut consider = |s: State, held: f64| {
        let v = seen(s);
        if v > best.0 + 1e-9 || (v >= best.0 - 1e-9 && held >= best.1) {
            best = (v, held, s.zoom);
        }
    };
    let mut now = 0.0;
    let mut moving = Move {
        from: still,
        to: still,
        start: 0.0,
        frames: 0.0,
    };
    // Lets time go by to `until`, considering every moment of it where the
    // picture can be seen best: the ends of what is linear, where its zoom
    // crosses the fit, and where opacity times zoom peaks.
    let pass = |moving: &Move, from: f64, until: f64, consider: &mut dyn FnMut(State, f64)| {
        let end = moving.end().clamp(from, until);
        let mut at = vec![from, end, until];
        if end > from {
            let (a, b) = (moving.at(from), moving.at(end));
            let length = end - from;
            let (dz, dop) = ((b.zoom - a.zoom) / length, (b.opaque - a.opaque) / length);
            if dz != 0.0 {
                at.push(from + (fit - a.zoom) / dz);
            }
            // (opaque + dop·t)(zoom + dz·t) peaks at t = -(opaque·dz +
            // zoom·dop) / (2·dop·dz).
            if dz != 0.0 && dop != 0.0 {
                at.push(from - (a.opaque * dz + a.zoom * dop) / (2.0 * dop * dz));
            }
        }
        at.retain(|t| (from..=until).contains(t));
        at.sort_by(f64::total_cmp);
        for t in at {
            consider(moving.at(t), 0.0);
        }
    };
    // Where a move left the picture, for as long as it rests there: from
    // the move's end to `now`, when the next one starts or the list ends.
    let rest = |moving: &Move, now: f64, consider: &mut dyn FnMut(State, f64)| {
        if now > moving.end() {
            consider(moving.to, now - moving.end());
        }
    };
    for &i in span {
        let c = &raw[i];
        let q = &c.parameters;
        let tenths = |v: i32| f64::from(v.clamp(0, TENTHS_MAX)) * FRAMES_PER_TENTH as f64;
        match c.code.to_i32() {
            MOVE_PICTURE if q.first() == Some(&number) && q.len() >= 15 => {
                rest(&moving, now, &mut consider);
                let from = moving.at(now);
                moving = Move {
                    from,
                    to: State {
                        zoom: f64::from(q[5].max(0)),
                        opaque: opacity(q[6]),
                    },
                    start: now,
                    frames: tenths(q[14]),
                };
                if q.get(15).is_some_and(|&w| w != 0) {
                    let until = now + moving.frames;
                    pass(&moving, now, until, &mut consider);
                    now = until;
                }
            }
            WAIT if !q.is_empty() => {
                let until = now + tenths(q[0]);
                pass(&moving, now, until, &mut consider);
                now = until;
            }
            _ => {}
        }
    }
    // What is still moving when the list ends goes on to its end.
    let until = moving.end().max(now);
    pass(&moving, now, until, &mut consider);
    rest(&moving, now, &mut consider);
    best.2.round() as i32
}

/// How opaque a transparency leaves the picture, 0 to 1.
fn opacity(transparency: i32) -> f64 {
    f64::from(100 - transparency.clamp(0, 100)) / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(code: i32, string: &str, parameters: &[i32]) -> schema::EventCommand {
        schema::EventCommand {
            code: schema::EventCommandCode::from_i32(code),
            string: string.to_string(),
            parameters: parameters.to_vec(),
            ..Default::default()
        }
    }

    fn show(number: i32, name: &str, zoom: i32, transparency: i32) -> schema::EventCommand {
        let p = [
            number,
            0,
            160,
            120,
            0,
            zoom,
            transparency,
            1,
            100,
            100,
            100,
            100,
            0,
            0,
        ];
        command(SHOW_PICTURE, name, &p)
    }

    fn moving(number: i32, zoom: i32, transparency: i32, tenths: i32) -> schema::EventCommand {
        let p = [
            number,
            0,
            160,
            120,
            0,
            zoom,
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
        command(MOVE_PICTURE, "", &p)
    }

    fn wait(tenths: i32) -> schema::EventCommand {
        command(WAIT, "", &[tenths])
    }

    fn zooms(raw: &[schema::EventCommand], size: (i64, i64)) -> Vec<i32> {
        settled(raw, &|_| Some(size))
            .iter()
            .filter(|c| [SHOW_PICTURE, MOVE_PICTURE].contains(&c.code.to_i32()))
            .map(|c| c.parameters[5])
            .collect()
    }

    /// The Way's opening logo, 548x277: from 1 % towards 300 % over 35
    /// seconds, taken after six of them —at 52 %— to 1000 % fading out in
    /// three tenths. It is seen best as it fills RM2k's screen across, at
    /// 58 %, a moment into the fade.
    #[test]
    fn the_logo_settles_where_it_fills_the_screen() {
        let raw = [
            show(1, "logo", 1, 0),
            moving(1, 300, 0, 350),
            wait(60),
            moving(1, 1000, 100, 30),
            wait(40),
        ];
        assert_eq!(zooms(&raw, (548, 277)), [58, 58, 58]);
    }

    /// "Proudly Presents", 467x73, grows from 1 % to 100 % as it fades
    /// out: seen best halfway, half faded.
    #[test]
    fn one_that_fades_as_it_grows_settles_halfway() {
        let raw = [show(2, "proudly", 1, 0), moving(2, 100, 100, 50), wait(55)];
        assert_eq!(zooms(&raw, (467, 73)), [50, 50]);
    }

    /// The title, 374x100: 75 % to 90 % as it appears, waiting, then 160 %
    /// fading out in two tenths: 90 %, where it rests.
    #[test]
    fn the_title_settles_where_it_rests() {
        let mut appear = moving(5, 90, 0, 20);
        appear.parameters[15] = 1;
        let mut out = moving(5, 160, 100, 2);
        out.parameters[15] = 1;
        let raw = [show(5, "title", 75, 70), appear, wait(20), out];
        assert_eq!(zooms(&raw, (374, 100)), [90, 90, 90]);
    }

    /// A background, 480x352, that grows from 50 % to 100 % as it
    /// appears: 100 %, though 67 % already fills the screen, because it
    /// is seen as much there and later.
    #[test]
    fn a_background_settles_where_it_ends() {
        let raw = [show(1, "hill", 50, 80), moving(1, 100, 0, 13), wait(100)];
        assert_eq!(zooms(&raw, (480, 352)), [100, 100]);
    }

    /// Desert Nightmare's `Hausszene2`, 320x240, map 170: three seconds at
    /// 100 %, then blown up to 450 % in five, opaque, and erased a second
    /// later. Seen as much all the way —it is RM2k's screen—, it is seen at
    /// where it rests longest, 100 %, and so left as it was.
    #[test]
    fn of_the_ties_where_it_rests_longest() {
        let mut blow = moving(3, 450, 0, 50);
        blow.parameters[15] = 1;
        let raw = [show(3, "scene", 100, 0), wait(20), wait(10), blow, wait(10)];
        assert_eq!(zooms(&raw, (320, 240)), [100, 450]);
    }

    /// Shown at 700 % and shrunk to 85 %: the console has nothing to shrink
    /// a small picture with, so it is shown where it fits, 89 % —360x41—.
    #[test]
    fn shown_over_a_hundred_it_settles_too() {
        let raw = [show(1, "lun", 700, 0), moving(1, 85, 0, 40), wait(47)];
        assert_eq!(zooms(&raw, (360, 41)), [89, 89]);
    }

    /// A Blurred Line's photos shrink from 100 % to nothing, and a big
    /// picture does that in mode 7: left as it is. The same with any shrink
    /// from a size the console draws.
    #[test]
    fn one_that_only_shrinks_is_left_as_it_is() {
        let raw = [show(20, "photo", 100, 0), moving(20, 0, 0, 20), wait(20)];
        assert_eq!(zooms(&raw, (320, 240)), [100, 0]);
        let raw = [show(1, "ship", 80, 40), moving(1, 30, 50, 20), wait(30)];
        assert_eq!(zooms(&raw, (64, 64)), [80, 30]);
    }

    /// A move to nothing of one that settles is a fade out at its size;
    /// and one shown over 100 % keeps that size in every move even where it
    /// is seen best at it —a 100x50 fits RM2k's screen up to 320 %—.
    #[test]
    fn a_move_to_nothing_fades_it_out() {
        let raw = [
            show(1, "name", 200, 0),
            moving(1, 25, 0, 10),
            wait(20),
            moving(1, 0, 0, 10),
        ];
        let out = settled(&raw, &|_| Some((100, 50)));
        assert_eq!(out[0].parameters[5], 200);
        assert_eq!((out[1].parameters[5], out[1].parameters[6]), (200, 0));
        assert_eq!((out[3].parameters[5], out[3].parameters[6]), (200, 100));
        let out = settled(&raw, &|_| Some((640, 480)));
        assert_eq!(out[0].parameters[5], 50, "where 640x480 fits");
        assert_eq!((out[3].parameters[5], out[3].parameters[6]), (50, 100));
    }

    /// The span ends at the number's next show or erase: what comes after
    /// is another picture's.
    #[test]
    fn the_next_show_or_erase_ends_it() {
        let raw = [
            show(1, "a", 1, 0),
            moving(1, 65, 0, 20),
            wait(30),
            command(ERASE_PICTURE, "", &[1]),
            show(1, "b", 100, 0),
            moving(1, 50, 0, 20),
        ];
        assert_eq!(zooms(&raw, (100, 20)), [65, 65, 100, 50]);
    }
}
