//! What a map does not show of its events: those that wait for a slot of the
//! cache, and those nothing draws.
//!
//! An event that is an object is not one that is seen. A map with a cache of
//! slots —[`crate::sprites::cache`]— draws the nearest to the middle of the
//! screen and the rest wait; past the console's table, one has no row; and
//! what the RAM left out is no event at all. Painting one into the ground may
//! cost the ground some colours, and **what that is worth is what is not seen
//! otherwise**: see `decor_fits` in [`crate::map`].
//!
//! Both are counted by how far each pixel is from its own colour. One not seen
//! shows the ground behind it, and one of the ground whose colour was merged,
//! the nearest that stayed: a trunk missing from the snow and a grey a shade
//! off are not the same loss, though they were as many pixels.
//!
//! And an object is drawn with one of the eight palettes of the sprites, which
//! may not have its colours: that counts the same, and painted it has the
//! ground's.
//!
//! For one that waits it is a share of that: over every place the camera
//! can be with it on screen, the ones where it has no slot. Who has one is the
//! console's own rule: the nearest, along both axes. It is an estimate, by
//! where everybody stands as the map loads.
//!
//! **It is asked of the map and not of one event**: a slot that one painted
//! leaves goes to the next that waited, which may be somebody nobody can
//! paint. So [`Waits::unseen`] answers for the whole map with some painted,
//! and what painting them gives is the difference.

use crate::sprites::cache::Wants;
use crate::sprites::character::{pose_origin, SPRITE_H, SPRITE_W};
use crate::sprites::npc::Graphic;
use crate::sprites::share::{CELL, SCREEN_H, SCREEN_W};
use adeleine::{lab_distance, Color};
use rm2k_render::Picture;
use rm2k_rules::charset::{OFFSET_X, OFFSET_Y};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Where an object is from its cell's corner: 32x32, its feet on the cell and
/// centred on it.
const LEFT: i32 = -8;
const TOP: i32 = -16;
const SIDE: i32 = 32;

/// The last place of the camera on an axis of a map of `cells`, by whole cells.
fn last(cells: i32, screen: i32) -> i32 {
    (cells * CELL - screen).max(0) / CELL
}

/// How far apart two colours look, in tenths of Lab.
pub fn apart(a: Color, b: Color) -> u64 {
    lab_distance(a, b).unsigned_abs().isqrt()
}

/// What a pose over the map is worth: how far its pixels are from what shows
/// where it is not drawn, and how many they are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Worth {
    pub look: u64,
    pub pixels: u64,
}

impl std::ops::AddAssign for Worth {
    fn add_assign(&mut self, other: Worth) {
        self.look += other.look;
        self.pixels += other.pixels;
    }
}

/// The [`Worth`] of `pose`, 24x32, on cell `(x, y)` of a map that shows
/// `behind` in each pixel.
pub fn worth(pose: &Picture, (x, y): (i64, i64), behind: impl Fn(i64, i64) -> Color) -> Worth {
    let mut out = Worth::default();
    let tile = i64::from(CELL);
    for (at, p) in pose.rgba.chunks_exact(4).enumerate() {
        if p[3] == 0 {
            continue;
        }
        let (px, py) = ((at % pose.width) as i64, (at / pose.width) as i64);
        let to = (
            x * tile + i64::from(OFFSET_X) + px,
            y * tile + i64::from(OFFSET_Y) + py,
        );
        let own = [p[0] >> 3, p[1] >> 3, p[2] >> 3];
        out.look += apart(own, behind(to.0, to.1));
        out.pixels += 1;
    }
    out
}

/// How far `palette` draws `pose` from its colours.
pub fn astray(pose: &Picture, palette: &[Color]) -> u64 {
    let nearest = |c: Color| palette.iter().map(|&p| apart(p, c)).min().unwrap_or(0);
    let mut known: HashMap<Color, u64> = HashMap::new();
    let drawn = pose.rgba.chunks_exact(4).filter(|p| p[3] != 0);
    drawn
        .map(|p| [p[0] >> 3, p[1] >> 3, p[2] >> 3])
        .map(|c| *known.entry(c).or_insert_with(|| nearest(c)))
        .sum()
}

/// [`worth`]'s look, by row of the pose.
pub fn rows(pose: &Picture, cell: (i64, i64), behind: impl Fn(i64, i64) -> Color) -> Vec<u64> {
    let row = |y: usize| {
        let mut one = Picture::transparent(pose.width, pose.height);
        let of = y * pose.width * 4..(y + 1) * pose.width * 4;
        one.rgba[of.clone()].copy_from_slice(&pose.rgba[of]);
        worth(&one, cell, &behind).look
    };
    (0..pose.height).map(row).collect()
}

/// A graphic's pose, cut from its sheet.
pub fn pose(sheet: &Picture, (_, index, pose): &Graphic) -> Picture {
    let (ox, oy) = pose_origin(*index, *pose);
    sheet.crop(ox, oy, SPRITE_W, SPRITE_H)
}

/// An object that asks the cache for a slot.
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub x: i32,
    pub y: i32,
    pub want: Wants,
    /// Its place in the map's table: of two as near, the first is drawn.
    pub event: usize,
    /// The events it draws, by RM2k id —more than one if they go in one
    /// object, [`crate::joined`]—, and what each is worth: [`Worth::look`].
    pub drawn: Vec<(i32, u64)>,
}

/// What a drawing puts over the hero if it is painted.
#[derive(Clone, Debug, PartialEq)]
pub struct Over {
    pub id: i32,
    pub y: i32,
    /// What it is worth, by row of its pose: [`rows`].
    pub rows: Vec<u64>,
}

/// Everything a map as it was converted may not show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waits {
    pub seats: Vec<Seat>,
    /// The cache's slots; `None` without one, where nobody waits.
    pub slots: Option<usize>,
    /// Those with no row in the console's table, which get one if others leave
    /// theirs, and what they are worth.
    pub rowless: Vec<(i32, u64)>,
    /// Those the console's RAM left out that could be painted, the same,
    /// whether they are or not.
    pub left_out: Vec<(i32, u64)>,
    /// By object, how far the palette it got draws it from its own colours:
    /// [`astray`].
    pub astray: Vec<(i32, u64)>,
    /// The events painted into the map already, of these or not, and whether
    /// the translucent ones are, blended.
    pub painted: BTreeSet<i32>,
    pub blended: bool,
    /// What goes over the hero of each event that could be painted.
    pub over: Vec<Over>,
    /// The lines of the screen of each box without its background that shows
    /// while the camera moves. It takes the layer above on them, which the map
    /// loses there; an object stays.
    pub boxes: Vec<(i32, i32)>,
    /// All of the above together: what a pixel of theirs is worth on average.
    pub all: Worth,
    pub width: i32,
    pub height: i32,
}

impl Waits {
    /// What `pixels` of the map fused into others are worth: as many of these
    /// events' on average, which is all that can be said of them.
    pub fn fused(&self, pixels: u64) -> u64 {
        pixels * self.all.look / self.all.pixels.max(1)
    }

    /// What is lost as it is: [`Waits::lost`].
    pub fn now(&self) -> u64 {
        self.lost(&self.painted)
    }

    /// What is not seen as it is: [`Waits::unseen`].
    pub fn waiting_now(&self) -> u64 {
        self.unseen(&self.painted)
    }

    /// The same, said as a part of all its events are worth.
    pub fn said(&self) -> String {
        self.share(self.waiting_now())
    }

    /// What is lost of the events with those `painted` in the ground: what is
    /// not seen, and how far the objects are drawn from their colours.
    pub fn lost(&self, painted: &BTreeSet<i32>) -> u64 {
        let objects = self.astray.iter().filter(|(id, _)| !painted.contains(id));
        self.unseen(painted) + objects.map(|o| o.1).sum::<u64>()
    }

    /// `look`, as a part of what all the map's events are worth.
    pub fn share(&self, look: u64) -> String {
        format!("{}%", (100 * look).div_ceil(self.all.look.max(1)))
    }

    /// What is not seen with the events `painted` in the ground.
    pub fn unseen(&self, painted: &BTreeSet<i32>) -> u64 {
        let out = |(id, _): &&(i32, u64)| !painted.contains(id);
        let left_out: u64 = self.left_out.iter().filter(out).map(|d| d.1).sum();
        // A painted one leaves its row to one that has none.
        let rows = |s: &&Seat| s.drawn.iter().all(|d| painted.contains(&d.0));
        let free = self.seats.iter().filter(rows).count();
        let rowless = self.rowless.iter().filter(out).skip(free);
        let shares = self.waiting(painted).into_iter().map(|(k, (waits, seen))| {
            let drawn = self.seats[k].drawn.iter().filter(out);
            drawn.map(|d| d.1).sum::<u64>() * waits / seen
        });
        let over = self.over.iter().filter(|o| painted.contains(&o.id));
        left_out
            + rowless.map(|d| d.1).sum::<u64>()
            + shares.sum::<u64>()
            + over.map(|o| self.hidden(o)).sum::<u64>()
    }

    /// What a box hides of `over` painted, on average over the places of the
    /// camera with it on screen and over the boxes.
    fn hidden(&self, over: &Over) -> u64 {
        let (mut hidden, mut places) = (0, 0);
        for cy in 0..=last(self.height, SCREEN_H) {
            let top = (over.y - cy) * CELL + OFFSET_Y;
            if top + over.rows.len() as i32 <= 0 || top >= SCREEN_H {
                continue;
            }
            places += self.boxes.len() as u64;
            for &(first, end) in &self.boxes {
                let on = (top..)
                    .zip(&over.rows)
                    .filter(|(y, _)| (first..end).contains(y));
                hidden += on.map(|(_, look)| look).sum::<u64>();
            }
        }
        hidden / places.max(1)
    }

    /// How much of what `ids` put over the hero a box hides, out of 256.
    pub fn behind_a_box(&self, ids: &BTreeSet<i32>) -> u64 {
        let over = self.over.iter().filter(|o| ids.contains(&o.id));
        let (hidden, all) = over.fold((0, 0), |(hidden, all), o| {
            (hidden + self.hidden(o), all + o.rows.iter().sum::<u64>())
        });
        256 * hidden / all.max(1)
    }

    /// The events on some screen where one waits, those with no row and those
    /// left out: the ones that painted may let something be seen.
    pub fn concerned(&self) -> BTreeSet<i32> {
        let mut out: BTreeSet<i32> = BTreeSet::new();
        self.each_screen(&BTreeSet::new(), |on_screen, had| {
            if had < on_screen.len() {
                let drawn = on_screen.iter().flat_map(|&k| &self.seats[k].drawn);
                out.extend(drawn.map(|d| d.0));
            }
        });
        out.extend(self.rowless.iter().chain(&self.left_out).map(|d| d.0));
        // Any row left is one for who has none.
        if !self.rowless.is_empty() {
            out.extend(self.seats.iter().flat_map(|s| &s.drawn).map(|d| d.0));
        }
        out
    }

    /// By seat that ever waits, in how many places of the camera it does and in
    /// how many it is on screen.
    fn waiting(&self, painted: &BTreeSet<i32>) -> BTreeMap<usize, (u64, u64)> {
        let mut out: BTreeMap<usize, (u64, u64)> = BTreeMap::new();
        let mut seen = vec![0u64; self.seats.len()];
        self.each_screen(painted, |on_screen, had| {
            for (place, &k) in on_screen.iter().enumerate() {
                seen[k] += 1;
                if place >= had {
                    out.entry(k).or_default().0 += 1;
                }
            }
        });
        for (k, share) in &mut out {
            share.1 = seen[*k];
        }
        out
    }

    /// Calls `each` with the seats on screen for every place of the camera, by
    /// whole cells: first the ones that have a slot, and how many those are.
    fn each_screen(&self, painted: &BTreeSet<i32>, mut each: impl FnMut(&[usize], usize)) {
        let Some(slots) = self.slots else {
            return;
        };
        let stays = |s: &Seat| s.drawn.iter().any(|d| !painted.contains(&d.0));
        let seats: Vec<usize> = (0..self.seats.len())
            .filter(|&k| stays(&self.seats[k]))
            .collect();
        let on = |at: i32, camera: i32, screen: i32| at > camera - SIDE && at < camera + screen;
        for cy in 0..=last(self.height, SCREEN_H) {
            let row: Vec<usize> = (seats.iter().copied())
                .filter(|&k| on(self.seats[k].y * CELL + TOP, cy * CELL, SCREEN_H))
                .collect();
            for cx in 0..=last(self.width, SCREEN_W) {
                let mut here: Vec<usize> = (row.iter().copied())
                    .filter(|&k| on(self.seats[k].x * CELL + LEFT, cx * CELL, SCREEN_W))
                    .collect();
                let wants: BTreeSet<&Wants> = here.iter().map(|&k| &self.seats[k].want).collect();
                if wants.len() <= slots {
                    each(&here, here.len());
                    continue;
                }
                // From the cell in the middle of the screen, where the camera
                // keeps whom it follows.
                let far = |k: usize| {
                    let s = &self.seats[k];
                    let across = (s.x - cx) * CELL - (SCREEN_W - CELL) / 2;
                    let down = (s.y - cy) * CELL - (SCREEN_H - CELL) / 2;
                    (across.abs() + down.abs(), s.event)
                };
                here.sort_by_key(|&k| far(k));
                let mut held: BTreeSet<&Wants> = BTreeSet::new();
                let (has, waits): (Vec<usize>, Vec<usize>) = here.iter().partition(|&&k| {
                    let want = &self.seats[k].want;
                    held.contains(want) || held.len() < slots && held.insert(want)
                });
                let had = has.len();
                each(&[has, waits].concat(), had);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seat(id: i32, x: i32, want: Wants) -> Seat {
        Seat {
            x,
            y: 7,
            want,
            event: id as usize,
            drawn: vec![(id, 100)],
        }
    }

    /// One screen, the hero's cell in the middle at 7 or 8 across.
    fn room(seats: Vec<Seat>, slots: usize) -> Waits {
        Waits {
            seats,
            slots: Some(slots),
            width: 16,
            height: 14,
            ..Waits::default()
        }
    }

    #[test]
    fn the_furthest_waits_and_a_painted_one_leaves_it_its_slot() {
        let three = [(1, 8), (2, 6), (3, 1)].map(|(id, x)| seat(id, x, Wants::Own(id as usize)));
        let waits = room(three.to_vec(), 2);
        assert_eq!(waits.unseen(&BTreeSet::new()), 100);
        assert_eq!(waits.unseen(&BTreeSet::from([1])), 0);
        assert_eq!(waits.concerned(), BTreeSet::from([1, 2, 3]));
        assert_eq!(room(three.to_vec(), 3).unseen(&BTreeSet::new()), 0);
    }

    #[test]
    fn one_that_shows_what_another_does_does_not_wait() {
        let same = [(1, 8), (2, 6), (3, 1)].map(|(id, x)| seat(id, x, Wants::Still(0)));
        assert_eq!(room(same.to_vec(), 1).unseen(&BTreeSet::new()), 0);
    }

    /// Two that are together only in some places of the camera: what waits is
    /// the share of them.
    #[test]
    fn what_waits_is_counted_by_the_places_of_the_camera() {
        let mut waits = room(
            vec![seat(1, 0, Wants::Own(1)), seat(2, 16, Wants::Own(2))],
            1,
        );
        waits.width = 32;
        // The camera goes from 0 to 16: the second is on screen in all, with
        // the first in the first two, and nearer in neither.
        let unseen = waits.unseen(&BTreeSet::new());
        assert!(unseen > 0 && unseen < 100, "{unseen}");
    }

    #[test]
    fn a_box_without_its_background_hides_what_is_painted_over_the_hero() {
        let mut waits = room(
            vec![seat(1, 8, Wants::Own(1)), seat(2, 1, Wants::Own(2))],
            1,
        );
        let over = |id: i32, y: i32| Over {
            id,
            y,
            rows: vec![2; 32],
        };
        // The second's drawing is on the first two rows of the screen, where the
        // box writes one line.
        waits.over = vec![over(1, 7), over(2, 1)];
        waits.boxes = vec![(8, 24)];
        assert_eq!(waits.unseen(&BTreeSet::from([1])), 0);
        assert_eq!(waits.unseen(&BTreeSet::from([2])), 32);
        assert!(
            waits.behind_a_box(&BTreeSet::from([1])) < waits.behind_a_box(&BTreeSet::from([2]))
        );
    }

    #[test]
    fn an_object_in_another_s_palette_loses_what_it_is_far_from_its_colours() {
        let mut pose = Picture::transparent(24, 32);
        pose.rgba[..8].copy_from_slice(&[248, 248, 248, 255, 0, 0, 0, 255]);
        assert_eq!(astray(&pose, &[[0, 0, 0], [31, 31, 31]]), 0);
        // White on black: the lightness from end to end.
        assert_eq!(astray(&pose, &[[0, 0, 0]]), 1000);
        let mut waits = room(vec![seat(1, 8, Wants::Own(1))], 1);
        waits.astray = vec![(1, 40)];
        assert_eq!(waits.unseen(&BTreeSet::new()), 0);
        assert_eq!(waits.lost(&BTreeSet::new()), 40);
        assert_eq!(waits.lost(&BTreeSet::from([1])), 0);
    }

    #[test]
    fn a_row_left_goes_to_one_that_had_none() {
        let waits = Waits {
            seats: vec![seat(1, 8, Wants::Own(1))],
            rowless: vec![(2, 30), (3, 40)],
            left_out: vec![(4, 5)],
            ..Waits::default()
        };
        assert_eq!(waits.unseen(&BTreeSet::new()), 75);
        assert_eq!(waits.unseen(&BTreeSet::from([1])), 45);
        assert_eq!(waits.unseen(&BTreeSet::from([1, 4])), 40);
        assert_eq!(waits.concerned(), BTreeSet::from([1, 2, 3, 4]));
    }
}
