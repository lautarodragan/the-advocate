//! How the eight object palettes are split among a map's characters, and
//! which events drawn with a tile get drawn at all.

use crate::sprites::character::{
    character_palette, nearest, sheet, sprite_colors, Key, Sheets, OBJ_COLORS, OBJ_PALETTES,
};
use crate::sprites::extras::{look_colors, look_with_room, TimerLook};
use crate::sprites::fail::{Bad, Result};
use crate::sprites::npc::Npc;
use adeleine::{lab_distance, merge_least_visible, Color};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The name an event drawn with a ChipSet tile gives its made-up sheet.
pub const TILE_PREFIX: &str = "@tile:";
/// The suffix of a translucent CharSet drawn dithered: it weighs what its
/// drawing weighs.
pub const DITHER_SUFFIX: &str = "~trama";
/// The suffix of a translucent CharSet the console mixes with its colour
/// math —see `colour_math` in rm2k-snes-convert—: the drawing as it is, in
/// a sprite palette of 4 to 7. See [`Ask::mixed_apart`].
pub const MIXED_SUFFIX: &str = "~mixed";

/// Whether a graphic is a translucent CharSet the console mixes: it goes in
/// a sprite palette of 4 to 7, and nobody opaque shares it.
pub fn mixed(key: &Key) -> bool {
    key.0.contains(MIXED_SUFFIX)
}

/// A map from characters to palettes that remembers the order each one was
/// first given one, which is the order the timer's candidates are looked
/// at in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaletteOf {
    order: Vec<Key>,
    number: HashMap<Key, usize>,
}

impl PaletteOf {
    pub fn get(&self, key: &Key) -> Option<usize> {
        self.number.get(key).copied()
    }

    pub fn contains(&self, key: &Key) -> bool {
        self.number.contains_key(key)
    }

    pub fn set(&mut self, key: Key, number: usize) {
        if !self.number.contains_key(&key) {
            self.order.push(key.clone());
        }
        self.number.insert(key, number);
    }

    fn remove(&mut self, key: &Key) {
        self.number.remove(key);
        self.order.retain(|k| k != key);
    }

    /// Every character with its palette, in the order they were given one.
    pub fn iter(&self) -> impl Iterator<Item = (&Key, usize)> {
        self.order.iter().map(|k| (k, self.number[k]))
    }
}

/// What the split decided for the whole map, which everything after it uses
/// as is: a second split in another order could give another count.
#[derive(Clone, Debug, Default)]
pub struct Split {
    /// Each palette's colours, in the order of its entries from 1.
    pub palettes: Vec<Vec<Color>>,
    pub palette_of: PaletteOf,
    /// The leader candidates that share the leaders' slot and keep their
    /// own colours: the console uploads them there when their turn to lead
    /// comes.
    pub own: BTreeSet<Key>,
    /// Those of [`own`](Split::own) that go beside the colours of a leader
    /// an event of the map draws too, in the entries it leaves: what the
    /// console uploads keeps the leader's, so its event does not change. See
    /// [`Looks`].
    pub beside: BTreeSet<Key>,
    /// The palettes of the leader candidates, which nobody else gets.
    pub leader_owned: BTreeSet<usize>,
    /// The leader candidates that are also an event of this map and found
    /// no palette of their own: they went into one of the map's like any
    /// other character, and when one of them leads the console uploads that
    /// palette's colours, which are already there. A flash of the hero would
    /// tint whoever shares it, but a map where something flashes the hero
    /// has no such leaders: the converter gives those events a copy of the
    /// graphic, which is not a leader's (`separate_from_hero`).
    pub shared_leaders: BTreeSet<Key>,
    /// Who was brought below fifteen colours to make room for the timer.
    pub caps: BTreeMap<Key, usize>,
    /// Who was drawn with someone else's palette, for lack of one.
    pub lent: BTreeSet<Key>,
    /// Which poses each character can show, which is what its fifteen
    /// colours are chosen over.
    pub poses: BTreeMap<Key, BTreeSet<i32>>,
}

impl Split {
    /// The colours of its palette `key` is drawn with, in the order of the
    /// entries from 1, when what it needs is `palette`: that, for one whose
    /// colours the console uploads —[`own`](Split::own)—, after the leader's
    /// it goes [`beside`](Split::beside); and the map's palette for the rest.
    pub fn entries(&self, key: &Key, palette: &[Color]) -> Vec<Color> {
        let base: &[Color] = match self.palette_of.get(key) {
            Some(n) if self.beside.contains(key) || !self.own.contains(key) => &self.palettes[n],
            _ => return palette.to_vec(),
        };
        let mut out = base.to_vec();
        if self.beside.contains(key) {
            out.extend(palette.iter().filter(|c| !base.contains(c)));
        }
        out
    }
}

/// Where the graphics only the hero shows go on a map with no leaders'
/// slot, which is one where every leader is an event too and has its
/// palette: see [`drawable_npcs`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Looks {
    /// With the map's characters, after them.
    WithTheMap,
    /// Each beside the colours of a leader that leaves it room; the rest,
    /// with the map's.
    Beside,
    /// And the rest in a slot of their own.
    Slot,
}

/// What `drawable_npcs` answered.
pub struct Drawable {
    /// The events that are drawn.
    pub npcs: Vec<Npc>,
    /// `(event, sheet)` of each graphic left out.
    pub discarded: Vec<(usize, String)>,
    pub split: Split,
    /// What it has to say, in order.
    pub notes: Vec<String>,
    /// The joins that brought the [`Ask::yielding`] graphics' palettes
    /// down so that fewer characters are lent one, in the order they were
    /// done: empty when the split kept its first order. See
    /// `drawable_npcs`.
    pub blended_joins: Vec<Joined>,
}

/// How much a CharSet weighs when splitting the palettes, which the game
/// decides: the one that weighs is served first. The dithered suffix does
/// not count: the weight belongs to the drawing.
fn weight(weights: &BTreeMap<String, i64>, charset: &str) -> i64 {
    let base = charset.split(DITHER_SUFFIX).next().unwrap_or("");
    weights.get(base).copied().unwrap_or(0)
}

/// The inputs of the split.
pub struct Ask<'a> {
    pub sheets: &'a Sheets,
    /// The characters the leader candidates are drawn with, in order.
    pub leaders: &'a [Key],
    /// How many palettes the characters get.
    pub cap: usize,
    pub route_graphics: &'a [Key],
    /// Those of them only the hero shows.
    pub hero_graphics: &'a BTreeSet<Key>,
    /// The ways the timer's digits can be drawn, the one with the most
    /// colours first; empty without a timer. See [`timer_looks`].
    pub timer_looks: &'a [TimerLook],
    /// The characters that appear in this map of the cartridge only.
    pub only_here: &'a HashSet<Key>,
    pub poses: &'a BTreeMap<Key, BTreeSet<i32>>,
    pub weights: &'a BTreeMap<String, i64>,
    /// The characters only masks draw —see `Decoration::mask` in
    /// `decor.rs`—: hidden behind BG1, which draws the piece, so their
    /// colours are never seen and only which pixels are opaque counts. They
    /// take no palette of their own while there is someone else's to borrow.
    pub masks: &'a BTreeSet<Key>,
    /// The graphics blended against their cell —a translucent CharSet,
    /// `blended` in the crate's `events`— of events that are only a drawing
    /// standing still —a window's light, a torch's glow—: they yield their palettes
    /// before any character is lent one. See `drawable_npcs`. A translucent
    /// character, which walks or talks, is not one of them: Dooms 2's map
    /// 1, where the party is chosen among ghosts, lent them before.
    pub yielding: &'a BTreeSet<Key>,
    /// Whether the graphics the console mixes —[`mixed`]— keep palettes
    /// apart from everyone else's: they go in 4 to 7, which the colour math
    /// reaches, and nobody opaque may be in one of those. See
    /// [`fit_mixed`] and [`deal_mixed`], which bring them there.
    pub mixed_apart: bool,
    /// Whether nothing but the characters wants the entries their palettes
    /// leave free —the timer, the rain, the sand, a picture—: then they go to
    /// the colours the lent ones miss most. See [`Splitter::fill`].
    pub free_entries: bool,
    /// The graphics of the pages that can never show, by event index: nobody
    /// sees them there, but one a route also gives somebody keeps the turn
    /// its page had. See [`drawable_npcs`].
    pub hidden: &'a [(usize, Key)],
}

/// The first sprite palette the colour math reaches.
pub const MIXED_FIRST: usize = 4;

/// Whether palette `number` of `split` holds a mixed graphic: see
/// [`Ask::mixed_apart`]. Not one that only shares the leaders' slot.
pub fn palette_mixed(split: &Split, number: usize) -> bool {
    split
        .palette_of
        .iter()
        .any(|(k, n)| n == number && !split.own.contains(k) && mixed(k))
}

struct Splitter<'a> {
    ask: &'a Ask<'a>,
    /// How many palettes a character may open: the map's, or one fewer
    /// while the characters go before the yielding ones, which keep one.
    cap: usize,
    split: Split,
    /// Who fits in no palette, in the order they came: see `lend`.
    pending: Vec<Key>,
}

impl Splitter<'_> {
    /// Whether the character's colours go into a palette there already is
    /// —a leader's too— without passing fifteen.
    fn merges(&self, key: &Key) -> Result<bool> {
        let image = sheet(self.ask.sheets, &key.0)?;
        let (palette, _, _) = character_palette(image, key.1, None, self.ask.poses.get(key))?;
        let apart = self.ask.mixed_apart;
        Ok(self.split.palettes.iter().enumerate().any(|(n, existing)| {
            !(apart && palette_mixed(&self.split, n))
                && existing.len() + palette.iter().filter(|c| !existing.contains(c)).count()
                    <= OBJ_COLORS
        }))
    }

    /// The first palette the character's colours fit in; a new one if there
    /// is room or it is `force`d; and otherwise **someone else's**, the one
    /// it is drawn nearest with. A character with odd colours is a
    /// visible error; one that is not drawn is a trap. `false` only when
    /// there is no palette at all that is not a leader's.
    fn fits(&mut self, key: &Key, force: bool, leader: bool) -> Result<bool> {
        // A mask borrows any palette there is, and is no loss: no colour of
        // it is ever seen.
        if self.ask.masks.contains(key)
            && self
                .split
                .palettes
                .iter()
                .enumerate()
                .any(|(n, p)| !self.split.leader_owned.contains(&n) && !p.is_empty())
        {
            self.pending.push(key.clone());
            return Ok(true);
        }
        let image = sheet(self.ask.sheets, &key.0)?;
        let (palette, _, _) = character_palette(image, key.1, None, self.ask.poses.get(key))?;
        // Apart, a mixed graphic only goes with mixed ones, and may open a
        // palette while 4 to 7 have one; an opaque one goes with opaque
        // ones, and opens them as it always did: `colour_math` joins them
        // down to four after the split.
        let apart = self.ask.mixed_apart;
        let is_mixed = mixed(key);
        let classes: Vec<bool> = (0..self.split.palettes.len())
            .map(|n| palette_mixed(&self.split, n))
            .collect();
        let same = |n: usize| !apart || classes[n] == is_mixed;
        let cap = if apart && is_mixed {
            self.cap.saturating_sub(MIXED_FIRST)
        } else {
            self.cap
        };
        let opened = if apart {
            classes.iter().filter(|&&c| c == is_mixed).count()
        } else {
            self.split.palettes.len()
        };
        let s = &mut self.split;
        for number in 0..s.palettes.len() {
            if (s.leader_owned.contains(&number) && !leader) || !same(number) {
                continue;
            }
            let mut union = s.palettes[number].clone();
            union.extend(palette.iter().filter(|c| !s.palettes[number].contains(c)));
            if union.len() <= OBJ_COLORS {
                s.palettes[number] = union;
                s.palette_of.set(key.clone(), number);
                return Ok(true);
            }
        }
        if force || opened < cap {
            if leader {
                s.leader_owned.insert(s.palettes.len());
            }
            s.palette_of.set(key.clone(), s.palettes.len());
            s.palettes.push(palette);
            return Ok(true);
        }
        // Someone else's. Which one is decided by `lend`, at the end, when
        // the palettes have every colour they are going to have: one that
        // looked far now can take, later, the colours that bring it near.
        if !s
            .palettes
            .iter()
            .enumerate()
            .any(|(n, p)| !s.leader_owned.contains(&n) && !p.is_empty() && same(n))
        {
            return Ok(false); // the console overwrites the leaders' with theirs
        }
        s.lent.insert(key.clone());
        self.pending.push(key.clone());
        Ok(true)
    }

    /// Gives each character that fits in no palette someone else's: the one
    /// it is drawn nearest with.
    ///
    /// What a palette costs is what the screen shows: each pixel of the
    /// poses the map shows, times how far its colour lands —its own
    /// palette's, or the nearest of the lent one, which is how the bank
    /// draws it—. How far, and not its square as a merge counts it: with
    /// the square, a palette that drew a few pixels very far lost to one
    /// that drew all of them a little off, and over the maps that lend in
    /// every game more characters came out worse (see "The palette a
    /// character is lent" in the book).
    ///
    /// Until 2026-10-17 it was how many pixels of all twelve poses missed,
    /// however near or far they went, and it was decided with the palettes
    /// as they were when the character's turn came: map 38 of A Blurred
    /// Line lent a chest of greys the browns' palette, because the other
    /// objects of its block, which the map never shows, missed fewer pixels
    /// there.
    fn lend(&mut self) -> Result<()> {
        if self.ask.free_entries && !self.ask.mixed_apart {
            self.fill()?;
        }
        for key in std::mem::take(&mut self.pending) {
            let image = sheet(self.ask.sheets, &key.0)?;
            let (_, _, mapping) = character_palette(image, key.1, None, self.ask.poses.get(&key))?;
            let counts = sprite_colors(image, key.1, self.ask.poses.get(&key));
            let apart = self.ask.mixed_apart;
            let is_mixed = mixed(&key);
            let classes: Vec<bool> = (0..self.split.palettes.len())
                .map(|n| palette_mixed(&self.split, n))
                .collect();
            let s = &mut self.split;
            let mut best: Option<(u64, usize)> = None;
            for (number, existing) in s.palettes.iter().enumerate() {
                if s.leader_owned.contains(&number)
                    || existing.is_empty()
                    || (apart && classes[number] != is_mixed)
                {
                    continue;
                }
                let cost: u64 = counts
                    .iter()
                    .map(|(c, n)| {
                        let own = mapping[c];
                        let shown = if existing.contains(&own) {
                            own
                        } else {
                            nearest(existing, own)
                        };
                        n * (lab_distance(*c, shown) as u64).isqrt()
                    })
                    .sum();
                if best.is_none_or(|(b, _)| cost < b) {
                    best = Some((cost, number));
                }
            }
            if let Some((_, number)) = best {
                s.palette_of.set(key, number);
            }
        }
        Ok(())
    }
}

impl Splitter<'_> {
    /// Puts in the entries the map's palettes leave free the colours the
    /// characters about to be lent one miss most: one at a time, the colour
    /// and the palette that bring all of them, each in the palette it is then
    /// drawn nearest with, closest to their CharSets. Nobody pays: an entry
    /// more only brings somebody nearer.
    fn fill(&mut self) -> Result<()> {
        let s = &mut self.split;
        let open: Vec<usize> = (0..s.palettes.len())
            .filter(|n| !s.leader_owned.contains(n) && !s.palettes[*n].is_empty())
            .collect();
        let mut free: usize = open
            .iter()
            .map(|&n| OBJ_COLORS.saturating_sub(s.palettes[n].len()))
            .sum();
        let far = |a: Color, b: Color| (lab_distance(a, b) as u64).isqrt();
        // Of each one its colours: the CharSet's, its own palette's and the
        // pixels; and how far each lands in each of the palettes.
        let mut lent: Vec<Vec<(Color, Color, u64)>> = Vec::new();
        if free > 0 {
            for key in self.pending.iter().filter(|k| !self.ask.masks.contains(k)) {
                let image = sheet(self.ask.sheets, &key.0)?;
                let poses = self.ask.poses.get(key);
                let (_, _, mapping) = character_palette(image, key.1, None, poses)?;
                lent.push(
                    sprite_colors(image, key.1, poses)
                        .into_iter()
                        .map(|(c, n)| (c, mapping[&c], n))
                        .collect(),
                );
            }
        }
        let wanted: BTreeSet<Color> = lent.iter().flatten().map(|&(_, own, _)| own).collect();
        while free > 0 {
            let lands: Vec<Vec<Vec<(u32, u64)>>> = lent
                .iter()
                .map(|colours| {
                    open.iter()
                        .map(|&p| {
                            colours
                                .iter()
                                .map(|&(c, own, n)| {
                                    let shown = nearest(&s.palettes[p], own);
                                    (lab_distance(shown, own) as u32, n * far(c, shown))
                                })
                                .collect()
                        })
                        .collect()
                })
                .collect();
            let costs: Vec<Vec<u64>> = lands
                .iter()
                .map(|of| of.iter().map(|l| l.iter().map(|x| x.1).sum()).collect())
                .collect();
            let least = |costs: &[u64]| costs.iter().copied().min().unwrap_or(0);
            let now: u64 = costs.iter().map(|c| least(c)).sum();
            let mut best: Option<(u64, usize, Color)> = None;
            for (at, &p) in open.iter().enumerate() {
                if s.palettes[p].len() >= OBJ_COLORS {
                    continue;
                }
                for &new in wanted.iter().filter(|c| !s.palettes[p].contains(c)) {
                    let after: u64 = lent
                        .iter()
                        .zip(&lands)
                        .zip(&costs)
                        .map(|((colours, lands), costs)| {
                            let here: u64 = colours
                                .iter()
                                .zip(&lands[at])
                                .map(|(&(c, own, n), &(d, cost))| {
                                    if (lab_distance(new, own) as u32) < d {
                                        n * far(c, new)
                                    } else {
                                        cost
                                    }
                                })
                                .sum();
                            least(costs).min(here)
                        })
                        .sum();
                    if after < now && best.is_none_or(|(b, ..)| after < b) {
                        best = Some((after, p, new));
                    }
                }
            }
            let Some((_, p, new)) = best else {
                break;
            };
            s.palettes[p].push(new);
            free -= 1;
        }
        Ok(())
    }
}

/// The map's events that are drawn —every one with a CharSet, and those
/// drawn with a tile **that fit**— and how the palettes are split.
///
/// First the leader candidates, then the events with a CharSet —the ones
/// that weigh first, the rest in map order—, then the graphics routes
/// change to, the timer's colours, and last the tiles, each one while it
/// fits. A tile left out is not drawn, but its event is still there: it
/// blocks and triggers all the same.
///
/// The leader candidates **share one palette**, because one leads at a
/// time: the console uploads the colours of whoever leads. Except the one
/// that is also an event of this map, which gets its own: its row uses it
/// at the same time as the hero. And nobody else goes into a leader's
/// palette: a flash of the hero is a tint of its palette, and would tint
/// whoever shared it.
///
/// A leader that is also an event gets its own **while one is left for the
/// rest**: a map that shows several of the leader candidates as events
/// —Dooms 2's map 1, where they are chosen— would otherwise give all eight
/// palettes to leaders and leave the other events with none. The ones that
/// do not get one are split later, with the events: see `shared_leaders`.
///
/// **The blended lights yield first.** On a map where that order lends a
/// character someone else's palette, the split is done again with the
/// [`Ask::yielding`] graphics last: the characters first, with one palette
/// fewer, and then those, whose palettes become one with each other
/// —the pair that loses least, as [`join_two`] chooses it— until they fit
/// in what is left. A colour lost in a beam of light shows less than a
/// character drawn in another one's colours: the carpet under the light is
/// already not the carpet. taro's, on 2026-12-08, after Asgar was drawn
/// with a zombie's greens on Vampires Dawn's Inneres Schloß, map 50, whose
/// ten window lights took four palettes. The second split is kept only if
/// it lends fewer characters and gives a palette to everyone the first one
/// did —a first version that made every blended graphic yield left Dooms
/// 2's map 1 with a leader candidate in none—; [`Drawable::blended_joins`]
/// says what it cost.
///
/// **A graphic of a page that can never show** —[`Ask::hidden`]— takes no
/// place, unless a route gives it to somebody: then it keeps the turn of its
/// page, or it would be behind every page's and lent what it had, as a chair
/// on The Longing Ribbon's map 33. And where somebody is drawn farther from
/// his colours without the others than with them, by what is seen, they keep
/// their place too: which character yields to the timer, on map 95, hangs on
/// who else is there.
///
/// **The looks only the hero takes** go in the leaders' slot. Where there is
/// none —every leader is an event too, and has a palette of the map's— each
/// goes beside the colours of a leader that leaves it room, and the rest in a
/// slot of their own, if nobody of the map is drawn farther from its colours
/// for it than what is not seen; otherwise, with the map's, last. See
/// [`Looks`].
///
/// **A leader candidate only a route gives an event** has a place among the
/// map's characters, if nobody else loses theirs for it: in the leaders'
/// palette it is drawn in the colours of whoever leads, as Ib's Mary was on
/// map 107, white and red, until 2026-12-23. Where the map has none left, two
/// palettes that look alike become one, if nobody is drawn farther from its
/// colours for it than what is not seen: the same Mary's two sheets on map
/// 73. Otherwise it stays there: on Vampires Dawn's map 6 a scene's Asgar
/// would leave a bush of the town pale for the whole game.
pub fn drawable_npcs(ask: &Ask, npcs: Vec<Npc>) -> Result<Drawable> {
    let drawn = |k: &Key| ask.sheets.get(&k.0).is_some_and(Option::is_some);
    let (turns, nobodys): (Vec<_>, Vec<_>) = ask
        .hidden
        .iter()
        .filter(|(_, k)| drawn(k))
        .cloned()
        .partition(|(_, k)| ask.route_graphics.contains(k) || ask.leaders.contains(k));
    let done = split_given(
        &Ask {
            hidden: &turns,
            ..*ask
        },
        npcs.clone(),
    )?;
    let shown: HashSet<Key> = npcs.iter().flat_map(Npc::keys).collect();
    let nobodys: HashSet<Key> = nobodys
        .into_iter()
        .map(|(_, k)| k)
        .filter(|k| !shown.contains(k))
        .collect();
    if nobodys.is_empty() {
        return Ok(done);
    }
    // With a place for those too: the colours come out in another order, and
    // where that serves somebody better by what is seen, it stays so.
    let all: Vec<(usize, Key)> = ask.hidden.iter().filter(|h| drawn(&h.1)).cloned().collect();
    let mut with = split_given(
        &Ask {
            hidden: &all,
            ..*ask
        },
        npcs,
    )?;
    for key in &nobodys {
        with.split.palette_of.remove(key);
        with.split.lent.remove(key);
        with.split.caps.remove(key);
    }
    let after = losses(ask, &done.split, ask.poses)?;
    let nobody_pays = losses(ask, &with.split, ask.poses)?
        .iter()
        .all(|(k, &loss)| after.get(k).is_some_and(|&a| a <= loss + SEEN_PAID))
        && done.discarded.iter().all(|d| with.discarded.contains(d));
    Ok(if nobody_pays { done } else { with })
}

/// [`drawable_npcs`], with the blended `stains` —the things on the floor or
/// over the hero that never move, whatever they do: `off_the_hero_s_layer` in
/// `decor.rs`— yielding their palettes too, **where that brings a character
/// nearer to its colours and no other farther than what is not seen**. Not
/// always, as the lights that are only a drawing: where the split has those
/// yield it tries no slot for the hero's looks, and on The Way's map 47 his
/// thirteen lost their colours for four drawings on the ground.
pub fn drawable_with_stains(ask: &Ask, npcs: Vec<Npc>, stains: &BTreeSet<Key>) -> Result<Drawable> {
    let without = drawable_npcs(ask, npcs.clone())?;
    if stains.is_empty() || without.split.lent.iter().all(|k| stains.contains(k)) {
        return Ok(without);
    }
    let yielding: BTreeSet<Key> = ask.yielding.union(stains).cloned().collect();
    let with = drawable_npcs(
        &Ask {
            yielding: &yielding,
            ..*ask
        },
        npcs,
    )?;
    let characters = |d: &Drawable| -> Result<BTreeMap<Key, u64>> {
        let mut of = losses(ask, &d.split, ask.poses)?;
        of.retain(|k, _| !yielding.contains(k));
        Ok(of)
    };
    let (before, after) = (characters(&without)?, characters(&with)?);
    let nobody_pays = before
        .iter()
        .all(|(k, &loss)| after.get(k).is_some_and(|&a| a <= loss + SEEN_PAID));
    let serves = before.iter().any(|(k, &loss)| {
        let gains = after.get(k).is_some_and(|&a| a + SEEN_GAIN <= loss);
        gains && !stains.contains(k)
    });
    let keeps = with.split.palettes.len() <= ask.cap
        && (with.discarded.iter()).all(|d| without.discarded.contains(d));
    Ok(if nobody_pays && serves && keeps {
        with
    } else {
        without
    })
}

/// The split of [`drawable_npcs`], with a place for every graphic of
/// [`Ask::hidden`].
fn split_given(ask: &Ask, npcs: Vec<Npc>) -> Result<Drawable> {
    let shown: HashSet<Key> = npcs.iter().flat_map(Npc::keys).collect();
    let given: HashSet<Key> = ask
        .leaders
        .iter()
        .filter(|k| {
            ask.route_graphics.contains(k) && !ask.hero_graphics.contains(*k) && !shown.contains(*k)
        })
        .cloned()
        .collect();
    let without = split_looks(ask, npcs.clone(), &HashSet::new())?;
    if given.is_empty() {
        return Ok(without);
    }
    let with = split_looks(ask, npcs.clone(), &given)?;
    let nobody_pays = with
        .split
        .lent
        .iter()
        .all(|k| given.contains(k) || without.split.lent.contains(k))
        && with.discarded.iter().all(|d| without.discarded.contains(d))
        && with.blended_joins.len() <= without.blended_joins.len();
    if nobody_pays && !given.iter().any(|k| with.split.lent.contains(k)) {
        return Ok(with);
    }
    // Then with a palette more for each, and the pairs that lose least made one
    // until the map's are enough: a palette somebody is not lent is worth more
    // than fifteen colours for each of two that look alike.
    let more = given.len();
    let joined = split_npcs(ask, npcs, &given, false, Looks::WithTheMap, more)?;
    let before = losses(ask, &without.split, ask.poses)?;
    let after = losses(ask, &joined.split, ask.poses)?;
    let serves = joined.split.palettes.len() <= ask.cap
        && (before.iter().filter(|(k, _)| !given.contains(*k)))
            .all(|(k, &loss)| after.get(k).is_some_and(|&a| a <= loss + SEEN_PAID))
        && given.iter().all(|k| !joined.split.lent.contains(k))
        && (joined.discarded.iter()).all(|d| without.discarded.contains(d));
    Ok(match (serves, nobody_pays) {
        (true, _) => joined,
        (false, true) => with,
        (false, false) => without,
    })
}

/// The split of [`drawable_npcs`] with the hero's looks where they serve
/// him best without anybody paying; `given`, the leader candidates that
/// count as the map's though no row draws them.
fn split_looks(ask: &Ask, npcs: Vec<Npc>, given: &HashSet<Key>) -> Result<Drawable> {
    let first = split_yielding(ask, npcs.clone(), given, Looks::WithTheMap)?;
    // Nor where the lights had to yield, or more palettes are open than there
    // are: there is none to spare, and each try joins them all again —a
    // minute on Vampires Dawn's map 95, with seventy-two—.
    if !first.blended_joins.is_empty() || first.split.palettes.len() > ask.cap {
        return Ok(first);
    }
    // With a slot, or with every look's colours there, nothing to gain.
    let before = losses(ask, &first.split, ask.poses)?;
    let mut mine = BTreeMap::new();
    for key in ask.hero_graphics {
        if let (Some(&loss), false) = (before.get(key), first.split.own.contains(key)) {
            mine.insert(key.clone(), loss);
        }
    }
    if mine.values().all(|&loss| loss == 0) {
        return Ok(first);
    }
    for looks in [Looks::Slot, Looks::Beside] {
        let tried = split_yielding(ask, npcs.clone(), given, looks)?;
        let after = losses(ask, &tried.split, ask.poses)?;
        let nobody_pays = before
            .iter()
            .all(|(k, &loss)| after.get(k).is_some_and(|&a| a <= loss + SEEN_PAID))
            && tried.discarded.iter().all(|d| first.discarded.contains(d))
            && tried.split.palettes.len() <= first.split.palettes.len()
            && tried.blended_joins.len() <= first.blended_joins.len();
        if nobody_pays && mine.iter().any(|(k, &loss)| after[k] < loss) {
            return Ok(tried);
        }
    }
    Ok(first)
}

/// The split of [`drawable_npcs`] with the blended lights yielding if it
/// serves.
fn split_yielding(
    ask: &Ask,
    npcs: Vec<Npc>,
    given: &HashSet<Key>,
    looks: Looks,
) -> Result<Drawable> {
    let first = split_npcs(ask, npcs.clone(), given, false, looks, 0)?;
    let characters_lent = |d: &Drawable| {
        d.split
            .lent
            .iter()
            .filter(|k| !ask.yielding.contains(*k))
            .count()
    };
    let yielding = npcs
        .iter()
        .flat_map(Npc::keys)
        .any(|k| ask.yielding.contains(&k));
    if characters_lent(&first) == 0 || !yielding {
        return Ok(first);
    }
    let second = split_npcs(ask, npcs, given, true, looks, 0)?;
    let everyone = first
        .split
        .palette_of
        .iter()
        .all(|(k, _)| second.split.palette_of.contains(k));
    if second.split.palettes.len() <= ask.cap
        && everyone
        && characters_lent(&second) < characters_lent(&first)
    {
        Ok(second)
    } else {
        Ok(first)
    }
}

/// One split, in the order [`drawable_npcs`] says; with `yielding_last`,
/// the [`Ask::yielding`] graphics after every character; and with `more`
/// palettes than the map's while the characters go in, joined back in pairs
/// before the timer and the tiles.
fn split_npcs(
    ask: &Ask,
    npcs: Vec<Npc>,
    given: &HashSet<Key>,
    yielding_last: bool,
    looks: Looks,
    more: usize,
) -> Result<Drawable> {
    let mut sp = Splitter {
        ask,
        cap: ask.cap + more,
        split: Split {
            poses: ask.poses.clone(),
            ..Split::default()
        },
        pending: Vec::new(),
    };
    let mut notes = Vec::new();
    let mut blended_joins = Vec::new();
    let held_back = |key: &Key| yielding_last && ask.yielding.contains(key);

    // The characters the map's events can show: what their rows draw, and
    // the leaders a route gives one of them. See `drawable_npcs`.
    let npc_keys: HashSet<Key> = npcs
        .iter()
        .flat_map(Npc::keys)
        .chain(given.iter().cloned())
        .collect();
    // The ones some page draws: a row only a route dresses waits for the
    // routes' graphics, after these. See `Npc::dressed`.
    let page_keys: HashSet<Key> = npcs
        .iter()
        .filter(|n| !n.dressed())
        .flat_map(Npc::keys)
        .collect();
    let mut seen: HashSet<Key> = HashSet::new();
    let mut slot_leader: Option<usize> = None;
    for key in ask.leaders {
        if seen.contains(key) || sprite_colors(sheet(ask.sheets, &key.0)?, key.1, None).is_empty() {
            continue;
        }
        // A leader that only a route dresses as an event —the party walking
        // in a scene, The Book of Three's map 64— does not take a palette of
        // its own before the map's characters: it goes with the routes'
        // graphics, while they fit, and shares like the leaders that do not
        // get one.
        if npc_keys.contains(key) && !page_keys.contains(key) {
            sp.split.shared_leaders.insert(key.clone());
            continue;
        }
        // Room for the rest: one palette for the other events. Only if it
        // asks for a new one: a leader whose colours go into another
        // leader's costs nothing.
        if npc_keys.contains(key) && sp.split.palettes.len() + 1 >= ask.cap && !sp.merges(key)? {
            sp.split.shared_leaders.insert(key.clone());
            continue;
        }
        seen.insert(key.clone());
        if npc_keys.contains(key) || slot_leader.is_none() {
            sp.fits(key, true, true)?;
            if !npc_keys.contains(key) {
                slot_leader = sp.split.palette_of.get(key);
            }
        } else {
            sp.split
                .palette_of
                .set(key.clone(), slot_leader.unwrap_or(0));
            sp.split.own.insert(key.clone());
        }
    }

    // The graphics only the hero shows —a `ChangeSpriteAssociation`'s, a
    // route's on the hero— are a leader's other looks, and they go like the
    // leaders that share the slot: in its palette, with colours of their
    // own that the console uploads when the hero takes them. That way they
    // take no palette from the map, and their pose bank is the same in every
    // map: drawn with someone else's palette, each map quantized it its own
    // way, and the cartridge carried one bank per map. Not one an event of
    // the map also draws, which needs its colours in the map's palette.
    let own_slot = slot_leader.is_none();
    if slot_leader.is_some() || looks != Looks::WithTheMap {
        for key in ask.route_graphics {
            if !ask.hero_graphics.contains(key)
                || seen.contains(key)
                || npc_keys.contains(key)
                || key.0.starts_with(TILE_PREFIX)
                || sprite_colors(sheet(ask.sheets, &key.0)?, key.1, None).is_empty()
            {
                continue;
            }
            let slot = match slot_leader {
                Some(slot) if !own_slot => slot,
                _ => {
                    // No leader's slot: beside a leader that leaves room,
                    // or in one of their own. See `Looks`.
                    let image = sheet(ask.sheets, &key.0)?;
                    let (palette, _, _) =
                        character_palette(image, key.1, None, ask.poses.get(key))?;
                    let room = sp.split.leader_owned.iter().copied().find(|&n| {
                        let theirs = &sp.split.palettes[n];
                        Some(n) != slot_leader
                            && theirs.len() + palette.iter().filter(|c| !theirs.contains(c)).count()
                                <= OBJ_COLORS
                    });
                    if let Some(n) = room {
                        sp.split.beside.insert(key.clone());
                        n
                    } else if let Some(slot) = slot_leader {
                        slot
                    } else if looks == Looks::Slot && sp.split.palettes.len() + 1 < ask.cap {
                        let slot = sp.split.palettes.len();
                        sp.split.palettes.push(palette);
                        sp.split.leader_owned.insert(slot);
                        slot_leader = Some(slot);
                        slot
                    } else {
                        continue;
                    }
                }
            };
            seen.insert(key.clone());
            sp.split.palette_of.set(key.clone(), slot);
            sp.split.own.insert(key.clone());
        }
    }

    // The CharSets of the pages, in map order except the ones that weigh.
    // Not a row only a route dresses: its graphic goes with the routes', after
    // these. On The Book of Three's map 64 five of them took Monster1's
    // palette, and the soldiers that stand there the whole race were drawn
    // pale with someone else's.
    let mut by_weight: Vec<&Npc> = npcs.iter().filter(|n| !n.dressed()).collect();
    by_weight.sort_by_key(|n| -weight(ask.weights, &n.charset));
    // The graphics held back keep one palette: see `drawable_npcs`.
    if yielding_last {
        sp.cap = ask.cap.saturating_sub(1).max(sp.split.palettes.len());
    }
    let mut held: Vec<Key> = Vec::new();
    // And with each event the graphics of its hidden pages.
    let hidden = |event: usize| {
        ask.hidden
            .iter()
            .filter(move |(e, _)| *e == event)
            .map(|(_, k)| k.clone())
    };
    let rows: HashSet<usize> = by_weight.iter().map(|n| n.event).collect();
    let mut turns: Vec<(i64, usize, Vec<Key>)> = by_weight
        .iter()
        .map(|n| {
            let keys = n.keys().into_iter().chain(hidden(n.event)).collect();
            (-weight(ask.weights, &n.charset), n.event, keys)
        })
        .collect();
    for (event, _) in ask.hidden {
        if !rows.contains(event) && !turns.iter().any(|t| t.1 == *event) {
            turns.push((0, *event, hidden(*event).collect()));
        }
    }
    turns.sort_by_key(|t| (t.0, t.1));
    for (_, _, keys) in turns {
        for key in keys {
            // A mask goes last, with the tiles: it borrows what the rest
            // leave. See `Ask::masks`.
            if !seen.contains(&key) && !key.0.starts_with(TILE_PREFIX) && !ask.masks.contains(&key)
            {
                seen.insert(key.clone());
                if held_back(&key) {
                    held.push(key);
                } else {
                    sp.fits(&key, false, false)?;
                }
            }
        }
    }
    // The graphics of command 34, while they fit; a transparent one asks
    // for nothing.
    for key in ask.route_graphics {
        if !seen.contains(key) && !sprite_colors(sheet(ask.sheets, &key.0)?, key.1, None).is_empty()
        {
            seen.insert(key.clone());
            if held_back(key) {
                held.push(key.clone());
            } else {
                sp.fits(key, false, false)?;
            }
        }
    }
    // The graphics held back, each in a palette of its own if it fits in
    // none, and then those palettes joined in pairs until the map's are
    // enough. Only palettes all of whose characters were held back are
    // joined: every other character is in `keep`.
    if yielding_last {
        sp.cap = ask.cap;
        for key in &held {
            sp.fits(key, true, false)?;
        }
        let keep: BTreeSet<Key> = sp
            .split
            .palette_of
            .iter()
            .map(|(k, _)| k.clone())
            .filter(|k| !held.contains(k))
            .collect();
        while sp.split.palettes.len() > ask.cap {
            match join_two(ask, &mut sp.split, &keep)? {
                Some(joined) => blended_joins.push(joined),
                None => break,
            }
        }
    }
    if more > 0 {
        sp.cap = ask.cap;
        while sp.split.palettes.len() > ask.cap {
            let Some(joined) = join_two(ask, &mut sp.split, &BTreeSet::new())? else {
                break;
            };
            let names = |keys: &[Key]| {
                let names: Vec<String> = keys.iter().map(|k| format!("{}:{}", k.0, k.1)).collect();
                names.join(", ")
            };
            notes.push(format!(
                "  two sprite palettes share one so that a leader a route gives an event has a \
                 place: {} with {}, {} colour(s) lost, {} of their {} shown pixels drawn in \
                 another colour",
                names(&joined.kept),
                names(&joined.joined),
                joined.colors_lost,
                joined.moved,
                joined.total
            ));
        }
    }
    // The timer before the tiles: it is on screen always, and a tile goes
    // in only while it fits.
    if let Some(whole) = ask.timer_looks.first() {
        let mut avoid = sp.split.leader_owned.clone();
        avoid.extend(
            (0..sp.split.palettes.len())
                .filter(|&n| ask.mixed_apart && palette_mixed(&sp.split, n)),
        );
        let palettes = &mut sp.split.palettes;
        if let Some((_, n)) = look_with_room(std::slice::from_ref(whole), palettes, &avoid) {
            for c in look_colors(whole) {
                if !palettes[n].contains(&c) {
                    palettes[n].push(c);
                }
            }
        }
    }

    let mut fit: HashSet<Key> = HashSet::new();
    let mut outside: HashSet<Key> = HashSet::new();
    let mut out = Vec::new();
    let mut discarded = Vec::new();
    for mut npc in npcs {
        for key in npc.keys() {
            if seen.contains(&key) || fit.contains(&key) || outside.contains(&key) {
                continue;
            }
            if sp.fits(&key, false, false)? {
                fit.insert(key);
            } else {
                outside.insert(key);
            }
        }
        npc.outside = npc
            .keys()
            .into_iter()
            .filter(|k| outside.contains(k))
            .collect();
        discarded.extend(npc.outside.iter().map(|k| (npc.event, k.0.clone())));
        if outside.contains(&(npc.charset.clone(), npc.index)) {
            npc.visible = false;
            npc.tile_pass = None;
            if !npc.changes {
                continue;
            }
            // The row stays for the other pages, hidden, with the fields of
            // the first of them that fits.
            let other = npc
                .graphics
                .iter()
                .flatten()
                .find(|g| !outside.contains(&(g.0.clone(), g.1)))
                .cloned();
            let Some((name, index, pose)) = other else {
                continue;
            };
            npc.charset = name;
            npc.index = index;
            npc.pose = pose;
        }
        out.push(npc);
    }

    // Everyone has a place but those lent one: theirs now, with every
    // palette whole. Before the timer's room, which counts who shares each.
    sp.lend()?;

    // And last, the timer, if it has nowhere to go: not a palette with room
    // for its digits, however few colours they are drawn with, nor a free
    // one. Then a character of a palette of its own loses what the look
    // with the fewest asks for, the one that moves the fewest pixels —the
    // ones in another map of the cartridge last: the pose bank is the
    // cartridge's—. Until 2026-12-23 the digits kept all their colours, and
    // where they are a dozen the character was drawn in the three to six
    // left.
    let s = &mut sp.split;
    let fewest = ask.timer_looks.last().map(look_colors).unwrap_or_default();
    if !fewest.is_empty()
        && s.palettes.len() >= OBJ_PALETTES
        && look_with_room(ask.timer_looks, &s.palettes, &s.leader_owned).is_none()
    {
        let mut singles: HashMap<usize, usize> = HashMap::new();
        for (_, n) in s.palette_of.iter() {
            *singles.entry(n).or_default() += 1;
        }
        type Cost = (bool, f64, Key);
        let mut best: Option<(Cost, Key, usize, usize, Vec<Color>)> = None;
        for (key, n) in s.palette_of.iter() {
            if s.leader_owned.contains(&n)
                || singles[&n] != 1
                || key.0.starts_with(TILE_PREFIX)
                || (ask.mixed_apart && mixed(key))
            {
                continue;
            }
            let foreign = !ask.only_here.contains(key);
            let counts = sprite_colors(sheet(ask.sheets, &key.0)?, key.1, ask.poses.get(key));
            if counts.is_empty() {
                continue;
            }
            let missing = fewest.iter().filter(|c| !s.palettes[n].contains(c)).count();
            // As many as leave the look its room once merged: one of the
            // merged colours can be one the look counted on.
            let mut new_cap = OBJ_COLORS - missing;
            let mut room = None;
            while room.is_none() && new_cap > 0 {
                let merged = merge_least_visible(&counts, new_cap)?;
                let kept: BTreeSet<Color> = merged.mapping.iter().copied().collect();
                let new = fewest.iter().filter(|c| !kept.contains(*c)).count();
                if kept.len() + new <= OBJ_COLORS {
                    room = Some((merged, kept));
                } else {
                    new_cap -= 1;
                }
            }
            let Some((merged, palette)) = room else {
                continue;
            };
            let moved: u64 = counts
                .iter()
                .zip(&merged.mapping)
                .filter(|((c, _), m)| c != *m)
                .map(|((_, v), _)| v)
                .sum();
            let total: u64 = counts.iter().map(|(_, v)| v).sum();
            let cost: Cost = (foreign, moved as f64 / total as f64, key.clone());
            let better = match &best {
                None => true,
                Some((b, ..)) => cost.partial_cmp(b) == Some(std::cmp::Ordering::Less),
            };
            if better {
                best = Some((cost, key.clone(), n, new_cap, palette.into_iter().collect()));
            }
        }
        if let Some(((foreign, ratio, _), key, n, new_cap, palette)) = best {
            notes.push(format!(
                "  to make room for the timer, {}:{} drops to {} colors ({:.2}% of its pixels){}",
                key.0,
                key.1,
                new_cap,
                100.0 * ratio,
                if foreign {
                    ", and with a pose bank of its own"
                } else {
                    ""
                }
            ));
            s.palettes[n] = palette;
            s.caps.insert(key, new_cap);
        }
    }

    hold(ask, &sp.split)?;
    Ok(Drawable {
        npcs: out,
        discarded,
        split: sp.split,
        notes,
        blended_joins,
    })
}

/// What [`join_two`] did: the characters of the two palettes that became one,
/// and what the screen loses for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Joined {
    /// The characters of the palette that stays, and of the one that went
    /// into it.
    pub kept: Vec<Key>,
    pub joined: Vec<Key>,
    /// How many distinct colours the two had together, past the fifteen a
    /// palette holds: the ones lost.
    pub colors_lost: usize,
    /// Of the pixels of their poses the map shows, how many are drawn in
    /// another colour than before, and of how many.
    pub moved: u64,
    pub total: u64,
}

/// Each character of `members` with the pixels of the poses the map shows,
/// by colour, and the colour each is drawn in with `palette` —its own
/// quantized one if the palette has it, the nearest otherwise, as
/// `build_characters` draws it—.
fn shown(ask: &Ask, members: &[Key], palette: &[Color]) -> Result<Vec<(Color, u64, Color)>> {
    let mut out = Vec::new();
    for key in members {
        let image = sheet(ask.sheets, &key.0)?;
        let poses = ask.poses.get(key);
        let (_, _, mapping) = character_palette(image, key.1, None, poses)?;
        for (c, n) in sprite_colors(image, key.1, poses) {
            let own = mapping[&c];
            let drawn = if palette.contains(&own) {
                own
            } else {
                nearest(palette, own)
            };
            out.push((c, n, drawn));
        }
    }
    Ok(out)
}

/// What drawing those pixels that way costs, as [`Splitter::lend`] counts
/// it: each pixel times how far its colour lands.
fn cost(pixels: &[(Color, u64, Color)]) -> u64 {
    pixels
        .iter()
        .map(|&(c, n, drawn)| n * (lab_distance(c, drawn) as u64).isqrt())
        .sum()
}

/// How far each character `split` draws lands from its CharSet's colours, in
/// tenths of Lab: the mean over the pixels of the poses `seen` says.
fn losses(
    ask: &Ask,
    split: &Split,
    seen: &BTreeMap<Key, BTreeSet<i32>>,
) -> Result<BTreeMap<Key, u64>> {
    let mut out = BTreeMap::new();
    for (key, number) in split.palette_of.iter() {
        let image = sheet(ask.sheets, &key.0)?;
        let counts = sprite_colors(image, key.1, seen.get(key));
        let pixels: u64 = counts.iter().map(|(_, n)| n).sum();
        if pixels == 0 || ask.masks.contains(key) {
            continue;
        }
        let cap = split.caps.get(key).copied();
        let (_, _, mapping) = character_palette(image, key.1, cap, ask.poses.get(key))?;
        let palette = &split.palettes[number];
        let drawn: Vec<(Color, u64, Color)> = counts
            .into_iter()
            .map(|(c, n)| {
                let own = mapping.get(&c).copied().unwrap_or(c);
                let kept = split.own.contains(key) || palette.contains(&own);
                (c, n, if kept { own } else { nearest(palette, own) })
            })
            .collect();
        out.insert(key.clone(), cost(&drawn) / pixels);
    }
    Ok(out)
}

/// How much a character has to gain for its colours to be chosen again, in
/// tenths of Lab: a mean of three units, which is seen. Less is not worth a
/// bank of poses of its own, which a character that other maps draw with the
/// twelve costs the cartridge: at one unit, shades nobody tells apart took the
/// last free bank of A Blurred Line.
const SEEN_GAIN: u64 = 30;
/// And how much anybody else may lose for it: one unit, which is not seen.
const SEEN_PAID: u64 = 10;

/// The poses to choose each character's colours from: [`Ask::poses`], and
/// only the ones in `seen` for those it helps. `seen` says fewer for some:
/// the ones the map's pages and routes can show.
///
/// **A character is taken one at a time, and stays only if nobody pays for
/// it.** Other colours pack otherwise: the palettes are handed out again, and
/// on a map that fills the eight someone else may be lent a worse one. So
/// nobody may land farther from its CharSet than with everyone's poses
/// counted, beyond what is not seen, and nobody may be left undrawn. One that
/// gains nothing stays as it was, with the bank it has on the other maps.
pub fn poses_that_help(
    ask: &Ask,
    npcs: &[Npc],
    seen: &BTreeMap<Key, BTreeSet<i32>>,
) -> Result<BTreeMap<Key, BTreeSet<i32>>> {
    // The free entries are for whoever is lent a palette once the poses are
    // settled: counted here, one that took an entry would pay for giving it
    // back. Vampires Dawn's map 219.
    let ask = &Ask {
        free_entries: false,
        ..*ask
    };
    let mut poses = ask.poses.clone();
    let fewer: Vec<&Key> = seen
        .iter()
        .filter(|(key, seen)| poses.get(*key).is_some_and(|p| p != *seen))
        .map(|(key, _)| key)
        .collect();
    if fewer.is_empty() {
        return Ok(poses);
    }
    let first = drawable_npcs(ask, npcs.to_vec())?;
    let before = losses(ask, &first.split, seen)?;
    let mut now = before.clone();
    for key in fewer {
        // One whose colours are all there has nothing to gain.
        if now.get(key).is_none_or(|&loss| loss < SEEN_GAIN) {
            continue;
        }
        let mut trial = poses.clone();
        trial.insert(key.clone(), seen[key].clone());
        let ask = Ask {
            poses: &trial,
            ..*ask
        };
        let after = losses(&ask, &drawable_npcs(&ask, npcs.to_vec())?.split, seen)?;
        let nobody_pays = before
            .iter()
            .all(|(k, &loss)| after.get(k).is_some_and(|&a| a <= loss + SEEN_PAID));
        if nobody_pays && after[key] + SEEN_GAIN <= now[key] {
            poses = trial;
            now = after;
        }
    }
    Ok(poses)
}

/// Makes two of the map's palettes one, to leave one free for something
/// that needs a whole one —an inn's gold window, see `arrow_obj` in
/// rm2k-snes-mapdata—: of every pair it can join, **the one that loses
/// least**, counted as [`Splitter::lend`] counts a lent palette, over the
/// pixels the map shows. The fifteen colours of the pair are the ones
/// Adeleine's merge keeps of both, weighed by those pixels, and each of
/// their characters is drawn with the nearest of them.
///
/// Not a leader's palette, which the console overwrites; nor one with a
/// character in `keep` —baked into the background, whose tiles keep its
/// colours—, nor one brought below fifteen for the timer, nor one with a
/// colour no character of it draws —the timer's—; nor, where they are kept
/// [apart](Ask::mixed_apart), a mixed one with an opaque one. `None` when no
/// pair is left.
///
/// The palette past the joined one moves down one, so the numbers stay
/// contiguous: the characters keep their colours, not their number.
pub fn join_two(ask: &Ask, split: &mut Split, keep: &BTreeSet<Key>) -> Result<Option<Joined>> {
    let mut members: Vec<Vec<Key>> = vec![Vec::new(); split.palettes.len()];
    // Not the masks that borrow a palette —see `Ask::masks`—: none of their
    // colours is seen, so they weigh nothing in what a join costs nor in
    // what it moves, and the renumbering below takes them along wherever
    // their palette goes.
    for (key, n) in split.palette_of.iter() {
        if !split.own.contains(key) && !ask.masks.contains(key) {
            members[n].push(key.clone());
        }
    }
    // Each candidate's pixels by the colour its palette draws them in.
    let mut weights: BTreeMap<usize, BTreeMap<Color, u64>> = BTreeMap::new();
    for (n, palette) in split.palettes.iter().enumerate() {
        let who = &members[n];
        if split.leader_owned.contains(&n)
            || who.is_empty()
            || who
                .iter()
                .any(|k| keep.contains(k) || split.caps.contains_key(k))
        {
            continue;
        }
        let mut w: BTreeMap<Color, u64> = BTreeMap::new();
        for (_, count, drawn) in shown(ask, who, palette)? {
            *w.entry(drawn).or_default() += count;
        }
        if palette.iter().all(|c| w.get(c).is_some_and(|&v| v > 0)) {
            weights.insert(n, w);
        }
    }
    let numbers: Vec<usize> = weights.keys().copied().collect();
    let mut best: Option<(u64, usize, usize, Vec<Color>, usize)> = None;
    for (a, &i) in numbers.iter().enumerate() {
        for &j in &numbers[a + 1..] {
            // Apart, a mixed palette and an opaque one are never one: it would
            // go in 4 to 7, and draw the opaque characters mixed.
            if ask.mixed_apart && palette_mixed(split, i) != palette_mixed(split, j) {
                continue;
            }
            let mut both = weights[&i].clone();
            for (c, v) in &weights[&j] {
                *both.entry(*c).or_default() += v;
            }
            let counts: Vec<(Color, u64)> = both.into_iter().collect();
            let palette: Vec<Color> = if counts.len() <= OBJ_COLORS {
                counts.iter().map(|&(c, _)| c).collect()
            } else {
                let merged = merge_least_visible(&counts, OBJ_COLORS)?;
                let set: BTreeSet<Color> = merged.mapping.into_iter().collect();
                set.into_iter().collect()
            };
            let who: Vec<Key> = members[i].iter().chain(&members[j]).cloned().collect();
            let before = cost(&shown(ask, &members[i], &split.palettes[i])?)
                + cost(&shown(ask, &members[j], &split.palettes[j])?);
            let after = cost(&shown(ask, &who, &palette)?);
            let delta = after.saturating_sub(before);
            if best.as_ref().is_none_or(|b| delta < b.0) {
                let lost = counts.len().saturating_sub(OBJ_COLORS);
                best = Some((delta, i, j, palette, lost));
            }
        }
    }
    let Some((_, i, j, palette, colors_lost)) = best else {
        return Ok(None);
    };
    let old: Vec<(Color, u64, Color)> = shown(ask, &members[i], &split.palettes[i])?
        .into_iter()
        .chain(shown(ask, &members[j], &split.palettes[j])?)
        .collect();
    let who: Vec<Key> = members[i].iter().chain(&members[j]).cloned().collect();
    let new = shown(ask, &who, &palette)?;
    let moved = old
        .iter()
        .zip(&new)
        .filter(|(o, n)| o.2 != n.2)
        .map(|(o, _)| o.1)
        .sum();
    let total = old.iter().map(|o| o.1).sum();
    split.palettes[i] = palette;
    split.palettes.remove(j);
    let renumbered: Vec<(Key, usize)> = split
        .palette_of
        .iter()
        .map(|(k, n)| {
            let n = match n {
                n if n == j => i,
                n if n > j => n - 1,
                n => n,
            };
            (k.clone(), n)
        })
        .collect();
    for (k, n) in renumbered {
        split.palette_of.set(k, n);
    }
    split.leader_owned = split
        .leader_owned
        .iter()
        .map(|&n| if n > j { n - 1 } else { n })
        .collect();
    Ok(Some(Joined {
        kept: members[i].clone(),
        joined: members[j].clone(),
        colors_lost,
        moved,
        total,
    }))
}

/// Brings a split done with [`Ask::mixed_apart`] to what the colour math
/// needs: **the opaque characters in four palettes**, 0 to 3, and the
/// mixed ones in what is left of 4 to 7 under `cap` —the battle
/// animation's box takes a whole one, and the console turns the math off
/// while it draws—. Each time one side has too many, **the pair of its
/// palettes that loses least becomes one**, as [`join_two`] chooses it,
/// and the answer says each join, `true` for a pair of mixed ones. A
/// palette with a character in `keep` —baked into the background— is
/// never joined. `Err` with why when no pair is left before they fit: the
/// caller splits again with everyone together.
///
/// taro's, on 2026-12-13, after the measurement in
/// `translucent-events-that-move-are-baked-opaque`: on thirteen of the
/// eighteen maps the opaque side joins one to three pairs, and the
/// converter's log says what each one costs.
pub fn fit_mixed(
    ask: &Ask,
    split: &mut Split,
    cap: usize,
    keep: &BTreeSet<Key>,
) -> Result<std::result::Result<Vec<(Joined, bool)>, String>> {
    let mut joins = Vec::new();
    loop {
        let classes: Vec<bool> = (0..split.palettes.len())
            .map(|n| palette_mixed(split, n))
            .collect();
        let mixed = classes.iter().filter(|&&c| c).count();
        let opaque = classes.len() - mixed;
        let side = if opaque > MIXED_FIRST {
            false
        } else if MIXED_FIRST + mixed > cap {
            true
        } else {
            return Ok(Ok(joins));
        };
        // The other side's characters are kept out of the join.
        let mut kept = keep.clone();
        kept.extend(
            split
                .palette_of
                .iter()
                .filter(|(k, _)| crate::sprites::split::mixed(k) != side)
                .map(|(k, _)| k.clone()),
        );
        match join_two(ask, split, &kept)? {
            Some(joined) => joins.push((joined, side)),
            None if side => {
                return Ok(Err(format!(
                    "they take {mixed} palettes where {} are left",
                    cap.saturating_sub(MIXED_FIRST)
                )))
            }
            None => {
                return Ok(Err(format!(
                    "the opaque characters take {opaque} palettes and no pair of them can join"
                )))
            }
        }
    }
}

/// The palettes of a split [`fit_mixed`] brought to size, renumbered: the
/// opaque ones from 0 in their order, empty ones up to 4 —the timer and
/// the rain go there before anywhere mixed—, and the mixed ones from 4.
pub fn deal_mixed(split: &mut Split) {
    let classes: Vec<bool> = (0..split.palettes.len())
        .map(|n| palette_mixed(split, n))
        .collect();
    let mut to = vec![0; classes.len()];
    let (mut opaque, mut mixed) = (0, MIXED_FIRST);
    for (n, &is_mixed) in classes.iter().enumerate() {
        if is_mixed {
            to[n] = mixed;
            mixed += 1;
        } else {
            to[n] = opaque;
            opaque += 1;
        }
    }
    let mut palettes = vec![Vec::new(); mixed];
    for (n, palette) in std::mem::take(&mut split.palettes).into_iter().enumerate() {
        palettes[to[n]] = palette;
    }
    split.palettes = palettes;
    let renumbered: Vec<(Key, usize)> = split
        .palette_of
        .iter()
        .map(|(k, n)| (k.clone(), to[n]))
        .collect();
    for (k, n) in renumbered {
        split.palette_of.set(k, n);
    }
    split.leader_owned = split.leader_owned.iter().map(|&n| to[n]).collect();
}

/// A shadow's map's characters, from 4: their palettes renumbered one by
/// one past four empty ones, so the colour math reaches them where the
/// shadow darkens —shadow.s in the runtime—. The caller checked they are
/// four or fewer. What goes in 0 to 3 is what is left: the timer, the rain,
/// the battle animation's box.
pub fn deal_high(split: &mut Split) {
    let count = split.palettes.len();
    let mut palettes = vec![Vec::new(); MIXED_FIRST];
    palettes.extend(std::mem::take(&mut split.palettes));
    split.palettes = palettes;
    let renumbered: Vec<(Key, usize)> = split
        .palette_of
        .iter()
        .map(|(k, n)| (k.clone(), n + MIXED_FIRST))
        .collect();
    for (k, n) in renumbered {
        split.palette_of.set(k, n);
    }
    split.leader_owned = split
        .leader_owned
        .iter()
        .map(|&n| n + MIXED_FIRST)
        .collect();
    debug_assert!(count <= MIXED_FIRST);
}

/// Stops if anyone but a leader candidate —or a look only the hero shows—
/// went into a leader's palette. It is a bug in the split, not a limit of
/// the map, so there is no loss to declare.
///
/// A flash of the hero is a tint of its palette —`paint_flash` in the
/// runtime—, so whoever shares it flashes with them, which RM2k does not
/// do: taro saw two tiles above some chests turn red with Talan in A
/// Blurred Line's Emitter Room. No capture shows it unless a case puts a
/// second sprite beside the one that flashes, so it is checked at every
/// build. Until 2026-11-25 it was that game's
/// `tests/tooling/test_flash_palette.py`, over three of its maps.
///
/// The leaders a map splits with the rest —`shared_leaders`— are not
/// looked at: they are in a palette of the map on purpose, and the
/// converter keeps them off the maps where something flashes the hero.
fn hold(ask: &Ask, split: &Split) -> Result<()> {
    for (key, number) in split.palette_of.iter() {
        if split.leader_owned.contains(&number)
            && !ask.leaders.contains(key)
            && !split.own.contains(key)
        {
            return Err(Bad::new(format!(
                "the split put {}:{} in palette {number}, which is a leader's: when the hero \
                 flashes, it would flash with them",
                key.0, key.1
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rm2k_render::Picture;

    /// A shadow's map's characters move to 4 to 7 whole —colours, who is in
    /// which, the leaders' palette—, and 0 to 3 are left empty for the rest.
    #[test]
    fn a_shadow_s_characters_go_from_four() {
        let mut split = Split {
            palettes: vec![vec![[1, 1, 1]], vec![[2, 2, 2]], vec![[3, 3, 3]]],
            ..Default::default()
        };
        split.palette_of.set(("Hero".into(), 0), 0);
        split.palette_of.set(("Agents".into(), 1), 2);
        split.leader_owned.insert(0);
        deal_high(&mut split);
        assert_eq!(split.palettes.len(), 7);
        assert!(split.palettes[..MIXED_FIRST].iter().all(Vec::is_empty));
        assert_eq!(split.palettes[6], vec![[3, 3, 3]]);
        assert_eq!(split.palette_of.get(&("Hero".into(), 0)), Some(4));
        assert_eq!(split.palette_of.get(&("Agents".into(), 1)), Some(6));
        assert_eq!(split.leader_owned, BTreeSet::from([4]));
    }

    /// A sheet of eight characters, each drawing `colours[k]` in stripes
    /// over every pose, in 5-bit colour.
    fn sheet_of(colours: &[Vec<Color>]) -> Picture {
        let mut picture = Picture::transparent(288, 256);
        for (k, palette) in colours.iter().enumerate() {
            let (ox, oy) = ((k % 4) * 72, (k / 4) * 128);
            for y in 0..128 {
                for x in 0..72 {
                    let c = palette[(x + y) % palette.len()];
                    let at = ((oy + y) * 288 + ox + x) * 4;
                    picture.rgba[at..at + 4].copy_from_slice(&[
                        c[0] << 3,
                        c[1] << 3,
                        c[2] << 3,
                        255,
                    ]);
                }
            }
        }
        picture
    }

    /// Fifteen colours of a ramp of one hue, from dark to full.
    fn ramp(hue: Color) -> Vec<Color> {
        (1..16u16)
            .map(|i| hue.map(|h| (u16::from(h) * i / 15) as u8))
            .collect()
    }

    /// Each of the eight characters in a palette of its own.
    fn one_each(sheets: &Sheets) -> Split {
        let mut split = Split::default();
        for k in 0..8 {
            let image = sheet(sheets, "C").unwrap();
            let (palette, _, _) = character_palette(image, k, None, None).unwrap();
            split.palette_of.set(("C".to_string(), k), k as usize);
            split.palettes.push(palette);
        }
        split
    }

    #[test]
    fn two_palettes_join_where_they_lose_least() {
        // 6 is 2 with its two lightest colours a step off: theirs is the
        // pair that loses least.
        let mut near = ramp([0, 0, 31]);
        near[13][0] = 1;
        near[14][0] = 1;
        let colours: Vec<Vec<Color>> = vec![
            ramp([31, 0, 0]),
            ramp([0, 31, 0]),
            ramp([0, 0, 31]),
            ramp([31, 31, 0]),
            ramp([31, 0, 31]),
            ramp([0, 31, 31]),
            near,
            ramp([31, 31, 31]),
        ];
        let sheets: Sheets = HashMap::from([("C".to_string(), Some(sheet_of(&colours)))]);
        let poses = BTreeMap::new();
        let leaders = [("C".to_string(), 0)];
        let (hero, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let ask = Ask {
            sheets: &sheets,
            leaders: &leaders,
            cap: OBJ_PALETTES,
            route_graphics: &[],
            hero_graphics: &hero,
            timer_looks: &[],
            only_here: &here,
            poses: &poses,
            weights: &weights,
            masks: &Default::default(),
            yielding: &Default::default(),
            mixed_apart: false,
            free_entries: false,
            hidden: &[],
        };
        let c = |k: i32| ("C".to_string(), k);

        // Character 0 leads: its palette is never joined.
        let mut split = one_each(&sheets);
        split.leader_owned.insert(0);
        let joined = join_two(&ask, &mut split, &BTreeSet::new())
            .unwrap()
            .unwrap();
        assert_eq!(
            (joined.kept.clone(), joined.joined.clone()),
            (vec![c(2)], vec![c(6)])
        );
        assert_eq!(joined.colors_lost, 2);
        assert!(
            joined.moved > 0 && joined.moved < joined.total,
            "{joined:?}"
        );
        assert_eq!(split.palettes.len(), 7);
        assert!(split.palettes[2].len() <= OBJ_COLORS);
        assert_eq!(split.palette_of.get(&c(6)), Some(2));
        assert_eq!(split.palette_of.get(&c(7)), Some(6));
        assert_eq!(split.leader_owned, BTreeSet::from([0]));

        // Baked into the background, 2 keeps its palette: another pair
        // joins, and loses more.
        let mut again = one_each(&sheets);
        let other = join_two(&ask, &mut again, &BTreeSet::from([c(2)]))
            .unwrap()
            .unwrap();
        assert!(!other.kept.contains(&c(2)) && !other.joined.contains(&c(2)));
        assert!(other.moved > joined.moved, "{other:?} against {joined:?}");
    }

    /// One that walks, drawn as character `index` of the sheet.
    fn walks(event: usize, index: i32) -> Npc {
        Npc {
            event,
            x: 0,
            y: 0,
            charset: "C".to_string(),
            index,
            pose: 1,
            layer: 1,
            blocks: true,
            speed: 3,
            animates: false,
            visible: true,
            translucent: false,
            changes: false,
            graphics: vec![Some(("C".to_string(), index, 1))],
            layers: vec![1],
            steps: vec![false],
            tile_pass: None,
            outside: Default::default(),
            appears: false,
        }
    }

    #[test]
    fn the_colours_come_from_the_poses_seen_where_nobody_pays() {
        // Character 0 is red facing up and grey in its other rows, as El
        // Dorado's jaguar shares its block with a jellyfish; character 1 is
        // grey whole.
        let (red, grey) = (ramp([31, 0, 0]), ramp([31, 31, 31]));
        let mut sheet = sheet_of(&[red.clone(), grey.clone()]);
        let greys = sheet_of(&[grey]);
        for y in 32..128 {
            let row = y * 288 * 4..(y * 288 + 72) * 4;
            sheet.rgba[row.clone()].copy_from_slice(&greys.rgba[row]);
        }
        let sheets: Sheets = HashMap::from([("C".to_string(), Some(sheet))]);
        let c = |k: i32| ("C".to_string(), k);
        let twelve: BTreeSet<i32> = (0..12).collect();
        let poses = BTreeMap::from([(c(0), twelve.clone()), (c(1), twelve.clone())]);
        let seen = BTreeMap::from([(c(0), BTreeSet::from([0, 1, 2])), (c(1), twelve)]);
        let (none, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let ask = |cap: usize| Ask {
            sheets: &sheets,
            leaders: &[],
            cap,
            route_graphics: &[],
            hero_graphics: &none,
            timer_looks: &[],
            only_here: &here,
            poses: &poses,
            weights: &weights,
            masks: &none,
            yielding: &none,
            mixed_apart: false,
            free_entries: false,
            hidden: &[],
        };
        let both = [walks(0, 0), walks(1, 1)];
        // A palette each: the first one's fifteen colours are its reds.
        let chosen = poses_that_help(&ask(2), &both, &seen).unwrap();
        assert_eq!(chosen, seen);
        let of_it = Ask {
            poses: &chosen,
            ..ask(2)
        };
        let split = drawable_npcs(&of_it, both.to_vec()).unwrap().split;
        assert_eq!(losses(&of_it, &split, &seen).unwrap()[&c(0)], 0);
        assert_eq!(split.palettes[0], {
            let mut reds = red;
            reds.sort();
            reds
        });
        // One palette for the two: the grey one is lent it, and would pay
        // for the reds.
        assert_eq!(poses_that_help(&ask(1), &both, &seen).unwrap(), poses);
        // Nobody else, and nothing to pay.
        let alone = poses_that_help(&ask(1), &both[..1], &seen).unwrap();
        assert_eq!(alone[&c(0)], seen[&c(0)]);
    }

    /// A leader candidate a route gives to an event that a page draws with
    /// something else, Ib's Mary on map 107: it needs its colours in the
    /// map's palettes. In the leaders' it shows whoever leads's.
    #[test]
    fn a_leader_a_route_gives_an_event_is_not_drawn_in_the_leader_s_colours() {
        let colours = vec![
            ramp([31, 0, 0]),
            ramp([0, 31, 0]),
            ramp([0, 0, 31]),
            ramp([31, 31, 0]),
        ];
        let sheets: Sheets = HashMap::from([("C".to_string(), Some(sheet_of(&colours)))]);
        let c = |k: i32| ("C".to_string(), k);
        let (none, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let (leaders, routes) = ([c(0), c(1)], [c(1), c(3)]);
        let only_the_hero = BTreeSet::from([c(3)]);
        let poses = BTreeMap::new();
        let ask = |hero_graphics| Ask {
            sheets: &sheets,
            leaders: &leaders,
            cap: OBJ_PALETTES,
            route_graphics: &routes,
            hero_graphics,
            timer_looks: &[],
            only_here: &here,
            poses: &poses,
            weights: &weights,
            masks: &none,
            yielding: &none,
            mixed_apart: false,
            free_entries: false,
            hidden: &[],
        };
        let npcs = [walks(0, 2)];
        let split = drawable_npcs(&ask(&only_the_hero), npcs.to_vec())
            .unwrap()
            .split;
        assert_ne!(split.palette_of.get(&c(1)), split.palette_of.get(&c(0)));
        assert!(!split.own.contains(&c(1)));
        // The one only the hero is given stays a look of the leader's.
        assert_eq!(split.palette_of.get(&c(3)), split.palette_of.get(&c(0)));
        // And so does the candidate, where no route gives it to an event.
        let both = BTreeSet::from([c(1), c(3)]);
        let split = drawable_npcs(&ask(&both), npcs.to_vec()).unwrap().split;
        assert!(split.own.contains(&c(1)));
    }

    /// And the same leader where there is no palette for it but someone
    /// else's: it stays in the leaders', and what the map draws keeps its
    /// own. Vampires Dawn's map 6 lost a bush's to a scene's Asgar.
    #[test]
    fn a_leader_a_route_gives_an_event_takes_no_one_s_palette() {
        let colours = vec![ramp([31, 0, 0]), ramp([0, 31, 0]), ramp([0, 0, 31])];
        let sheets: Sheets = HashMap::from([
            ("C".to_string(), Some(sheet_of(&colours))),
            (
                format!("{TILE_PREFIX}T:1"),
                Some(sheet_of(&[ramp([31, 31, 0])])),
            ),
        ]);
        let c = |k: i32| ("C".to_string(), k);
        let tile = (format!("{TILE_PREFIX}T:1"), 0);
        let (none, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let (leaders, routes, poses) = ([c(0), c(1)], [c(1)], BTreeMap::new());
        let ask = |cap| Ask {
            sheets: &sheets,
            leaders: &leaders,
            cap,
            route_graphics: &routes,
            hero_graphics: &none,
            timer_looks: &[],
            only_here: &here,
            poses: &poses,
            weights: &weights,
            masks: &none,
            yielding: &none,
            mixed_apart: false,
            free_entries: false,
            hidden: &[],
        };
        let mut bush = walks(1, 0);
        bush.charset = tile.0.clone();
        bush.graphics = vec![Some((tile.0.clone(), 0, 1))];
        let npcs = [walks(0, 2), bush];
        // The hero, the character and the bush: three, and no more.
        let split = drawable_npcs(&ask(3), npcs.to_vec()).unwrap().split;
        assert!(!split.lent.contains(&tile));
        assert!(split.own.contains(&c(1)));
        // With one more, both.
        let split = drawable_npcs(&ask(4), npcs.to_vec()).unwrap().split;
        assert!(!split.lent.contains(&tile));
        assert!(!split.own.contains(&c(1)) && !split.lent.contains(&c(1)));
    }

    /// Two stains on the floor, in reds almost the same, take the palettes of a
    /// map with two characters and three palettes: they share one where it is
    /// a character that lacks it, and keep theirs where nobody does.
    #[test]
    fn stains_yield_only_where_a_character_gains() {
        let colours = vec![
            ramp([31, 0, 0]),
            ramp([31, 1, 0]),
            ramp([0, 31, 0]),
            ramp([0, 0, 31]),
        ];
        let sheets: Sheets = HashMap::from([("C".to_string(), Some(sheet_of(&colours)))]);
        let c = |k: i32| ("C".to_string(), k);
        let (none, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let poses = BTreeMap::new();
        let ask = Ask {
            sheets: &sheets,
            leaders: &[],
            cap: 3,
            route_graphics: &[],
            hero_graphics: &none,
            timer_looks: &[],
            only_here: &here,
            poses: &poses,
            weights: &weights,
            masks: &none,
            yielding: &none,
            mixed_apart: false,
            free_entries: false,
            hidden: &[],
        };
        let stains = BTreeSet::from([c(0), c(1)]);
        let npcs = [walks(0, 0), walks(1, 1), walks(2, 2), walks(3, 3)];
        let split = |n: usize| {
            drawable_with_stains(&ask, npcs[..n].to_vec(), &stains)
                .unwrap()
                .split
        };
        let all = split(4);
        assert!(all.lent.is_empty(), "{:?}", all.lent);
        assert_eq!(all.palette_of.get(&c(0)), all.palette_of.get(&c(1)));
        let fewer = split(3);
        assert_ne!(fewer.palette_of.get(&c(0)), fewer.palette_of.get(&c(1)));
    }

    /// Two leaders a route gives events, in blues that are almost the same, on a
    /// map whose characters take every palette, two of them in yellows as near:
    /// each pair shares one, and nobody is drawn in another's colours. Ib's
    /// map 73.
    #[test]
    fn leaders_a_route_gives_events_have_the_palette_of_two_that_look_alike() {
        let colours = vec![
            ramp([31, 0, 0]),
            ramp([0, 0, 31]),
            ramp([0, 1, 31]),
            ramp([0, 31, 0]),
            ramp([31, 31, 0]),
            ramp([31, 30, 0]),
        ];
        let sheets: Sheets = HashMap::from([("C".to_string(), Some(sheet_of(&colours)))]);
        let c = |k: i32| ("C".to_string(), k);
        let (none, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let (leaders, routes, poses) = ([c(0), c(1), c(2)], [c(1), c(2)], BTreeMap::new());
        let ask = |cap| Ask {
            sheets: &sheets,
            leaders: &leaders,
            cap,
            route_graphics: &routes,
            hero_graphics: &none,
            timer_looks: &[],
            only_here: &here,
            poses: &poses,
            weights: &weights,
            masks: &none,
            yielding: &none,
            mixed_apart: false,
            free_entries: false,
            hidden: &[],
        };
        let npcs = [walks(0, 3), walks(1, 4), walks(2, 5)];
        // The hero, the blues, the green and the yellows: four.
        let split = drawable_npcs(&ask(4), npcs.to_vec()).unwrap().split;
        assert!(split.lent.is_empty(), "{:?}", split.lent);
        let of = |k: i32| split.palette_of.get(&c(k));
        assert_eq!((of(1), of(4)), (of(2), of(5)));
        let seen = losses(&ask(4), &split, &poses).unwrap();
        assert!((3..6).all(|k| seen[&c(k)] <= SEEN_PAID), "{seen:?}");
        assert!([1, 2].iter().all(|&k| !split.own.contains(&c(k))));
    }

    /// A map with a translucent character the console mixes, in yellows almost
    /// those of an opaque one: the palette a route's leader needs does not
    /// come from joining those two, which would put the opaque one in 4 to 7,
    /// drawn mixed.
    #[test]
    fn a_leader_a_route_gives_an_event_joins_no_mixed_palette_with_an_opaque_one() {
        let colours = vec![
            ramp([31, 0, 0]),
            ramp([0, 0, 31]),
            ramp([0, 31, 0]),
            ramp([0, 31, 1]),
            ramp([31, 31, 0]),
            ramp([31, 0, 31]),
        ];
        let glow = format!("G{MIXED_SUFFIX}");
        let sheets: Sheets = HashMap::from([
            ("C".to_string(), Some(sheet_of(&colours))),
            (glow.clone(), Some(sheet_of(&[ramp([31, 30, 0])]))),
        ]);
        let c = |k: i32| ("C".to_string(), k);
        let (none, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let (leaders, routes, poses) = ([c(0), c(1)], [c(1)], BTreeMap::new());
        let ask = Ask {
            sheets: &sheets,
            leaders: &leaders,
            cap: MIXED_FIRST + 1,
            route_graphics: &routes,
            hero_graphics: &none,
            timer_looks: &[],
            only_here: &here,
            poses: &poses,
            weights: &weights,
            masks: &none,
            yielding: &none,
            mixed_apart: true,
            free_entries: false,
            hidden: &[],
        };
        let mut light = walks(4, 0);
        light.charset = glow.clone();
        light.graphics = vec![Some((glow, 0, 1))];
        let npcs = vec![walks(0, 2), walks(1, 3), walks(2, 4), walks(3, 5), light];
        let split = drawable_npcs(&ask, npcs).unwrap().split;
        let with =
            |n: usize, is: bool| (split.palette_of.iter()).any(|(k, m)| m == n && mixed(k) == is);
        let both = (0..split.palettes.len()).find(|&n| with(n, true) && with(n, false));
        assert_eq!(both, None, "{:?}", split.palette_of);
    }

    /// Every leader is an event of the map too, so there is no leaders' slot
    /// for the graphics only the hero shows. `short` is the leader with few
    /// colours; the rest of the map is `others` characters, in a cap of
    /// palettes; the hero's looks are characters 5 to 7.
    fn looks_of(short: usize, others: usize, cap: usize) -> (Split, BTreeMap<Key, u64>) {
        let c = |k: i32| ("C".to_string(), k);
        let mut colours = vec![
            ramp([31, 0, 0]),
            ramp([0, 31, 0]),
            ramp([0, 0, 31]),
            ramp([31, 31, 0]),
            ramp([0, 31, 31]),
            ramp([31, 0, 31])[8..].to_vec(),
            ramp([31, 15, 0])[8..].to_vec(),
            ramp([15, 31, 15])[8..].to_vec(),
        ];
        colours[0].truncate(short);
        let sheets: Sheets = HashMap::from([("C".to_string(), Some(sheet_of(&colours)))]);
        let (none, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let routes = [c(5), c(6), c(7)];
        let hero = BTreeSet::from(routes.clone());
        let poses = BTreeMap::new();
        let ask = Ask {
            sheets: &sheets,
            leaders: &[c(0)],
            cap,
            route_graphics: &routes,
            hero_graphics: &hero,
            timer_looks: &[],
            only_here: &here,
            poses: &poses,
            weights: &weights,
            masks: &none,
            yielding: &none,
            mixed_apart: false,
            free_entries: false,
            hidden: &[],
        };
        let npcs: Vec<Npc> = (0..=others).map(|k| walks(k, k as i32)).collect();
        let split = drawable_npcs(&ask, npcs).unwrap().split;
        let losses = losses(&ask, &split, &poses).unwrap();
        (split, losses)
    }

    /// The Frozen World's battle, map 1: its cursor is the hero drawn as a
    /// plate, the map's palettes are full, and one of its leaders has five
    /// colours. The plate goes in the ten entries he leaves, and what the
    /// console uploads for it starts with his five.
    #[test]
    fn a_look_of_the_hero_s_goes_beside_a_leader_that_leaves_it_room() {
        let (split, losses) = looks_of(5, 4, 5);
        let leader = split.palettes[0].clone();
        assert_eq!(leader.len(), 5);
        for k in 5..8 {
            let look = ("C".to_string(), k);
            assert_eq!(split.palette_of.get(&look), Some(0));
            assert_eq!(losses[&look], 0, "{look:?} is drawn in other colours");
            let own: Vec<Color> = vec![[1, 2, 3]; 1];
            assert_eq!(split.entries(&look, &own), [leader.clone(), own].concat());
        }
        assert!(
            losses.values().all(|&l| l == 0),
            "somebody paid: {losses:?}"
        );
    }

    /// The Longing Ribbon's girl, who walks as an event on most of its maps:
    /// her nightgown and the rest of what she turns into take one palette
    /// between them, not one each, and the map's keep theirs.
    #[test]
    fn the_hero_s_looks_share_a_slot_where_every_leader_is_an_event() {
        let (split, losses) = looks_of(15, 3, 5);
        let slot = split.palette_of.get(&("C".to_string(), 5));
        assert!(slot.is_some_and(|n| split.leader_owned.contains(&n) && n != 0));
        for k in 5..8 {
            assert_eq!(split.palette_of.get(&("C".to_string(), k)), slot);
        }
        assert!(losses.values().all(|&l| l == 0), "{losses:?}");
    }

    /// And where a slot of theirs would lend an event of the map someone
    /// else's palette, they are lent one themselves, as before.
    #[test]
    fn the_hero_s_looks_take_no_one_s_palette() {
        let (split, losses) = looks_of(15, 4, 5);
        for k in 0..5 {
            assert_eq!(losses[&("C".to_string(), k)], 0);
        }
        assert_eq!(split.own, BTreeSet::new());
        assert_eq!(split.lent.len(), 3);
    }

    /// Two characters fill two palettes, one of them but for three entries; a
    /// third, greens and a red, is lent one. With the entries free it gets its
    /// three commonest there, and the other two do not change; if something
    /// else may want them, they stay free.
    #[test]
    fn the_free_entries_go_to_the_one_that_is_lent_a_palette() {
        let mut stranger = ramp([0, 31, 0])[..14].to_vec();
        stranger.push([31, 0, 0]);
        let colours = vec![ramp([31, 31, 0]), ramp([0, 0, 31])[3..].to_vec(), stranger];
        let sheets: Sheets = HashMap::from([("C".to_string(), Some(sheet_of(&colours)))]);
        let (none, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let poses = BTreeMap::new();
        let ask = |free_entries: bool| Ask {
            sheets: &sheets,
            leaders: &[],
            cap: 2,
            route_graphics: &[],
            hero_graphics: &none,
            timer_looks: &[],
            only_here: &here,
            poses: &poses,
            weights: &weights,
            masks: &none,
            yielding: &none,
            mixed_apart: false,
            free_entries,
            hidden: &[],
        };
        let npcs = [walks(0, 0), walks(1, 1), walks(2, 2)];
        let kept = drawable_npcs(&ask(false), npcs.to_vec()).unwrap().split;
        let filled = drawable_npcs(&ask(true), npcs.to_vec()).unwrap().split;
        assert_eq!((kept.palettes[1].len(), filled.palettes[1].len()), (12, 15));
        assert_eq!(kept.palettes[0], filled.palettes[0]);
        assert_eq!(kept.palettes[1], filled.palettes[1][..12]);
        let loss = |split: &Split| losses(&ask(true), split, &poses).unwrap();
        let (before, after) = (loss(&kept), loss(&filled));
        let c = |k: i32| ("C".to_string(), k);
        assert!(after[&c(2)] < before[&c(2)], "{after:?} against {before:?}");
        assert_eq!((after[&c(0)], after[&c(1)]), (0, 0));
    }

    /// The Longing Ribbon's map 33: a chair two events were drawn with, one
    /// on a page that can never show and the other by a route. Dropping the
    /// page sent it behind everybody, and it was lent a palette.
    #[test]
    fn a_graphic_a_route_gives_keeps_the_turn_of_its_hidden_page() {
        let colours = vec![ramp([31, 0, 0]), ramp([0, 31, 0]), ramp([0, 0, 31])];
        let sheets: Sheets = HashMap::from([("C".to_string(), Some(sheet_of(&colours)))]);
        let c = |k: i32| ("C".to_string(), k);
        let (none, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let (poses, routes) = (BTreeMap::new(), [c(2)]);
        let npcs = [walks(0, 0), walks(2, 1)];
        let lent = |hidden: &[(usize, Key)]| {
            let ask = Ask {
                sheets: &sheets,
                leaders: &[],
                cap: 2,
                route_graphics: &routes,
                hero_graphics: &none,
                timer_looks: &[],
                only_here: &here,
                poses: &poses,
                weights: &weights,
                masks: &none,
                yielding: &none,
                mixed_apart: false,
                free_entries: false,
                hidden,
            };
            drawable_npcs(&ask, npcs.to_vec()).unwrap().split.lent
        };
        assert_eq!(lent(&[]), BTreeSet::from([c(2)]));
        // Its page was between the two: the second is the one lent, as it was.
        assert_eq!(lent(&[(1, c(2))]), BTreeSet::from([c(1)]));
        // One nobody else is given takes nothing.
        assert_eq!(lent(&[(1, c(1)), (1, c(3))]), BTreeSet::from([c(2)]));
    }

    /// And one nobody is given keeps its place where somebody lives off it: a
    /// character lent the palette it takes, all but its own colours, would be
    /// drawn in greens or blues without it.
    #[test]
    fn a_hidden_graphic_keeps_its_place_where_somebody_would_pay() {
        let colours = vec![
            ramp([0, 0, 31]),
            ramp([0, 31, 0]),
            ramp([31, 2, 0]),
            ramp([31, 0, 0]),
        ];
        let sheets: Sheets = HashMap::from([("C".to_string(), Some(sheet_of(&colours)))]);
        let c = |k: i32| ("C".to_string(), k);
        let (none, here, weights) = (BTreeSet::new(), HashSet::new(), BTreeMap::new());
        let poses = BTreeMap::new();
        let npcs = [walks(1, 0), walks(2, 1), walks(3, 2)];
        let split = |hidden: &[(usize, Key)]| {
            let ask = Ask {
                sheets: &sheets,
                leaders: &[],
                cap: 2,
                route_graphics: &[],
                hero_graphics: &none,
                timer_looks: &[],
                only_here: &here,
                poses: &poses,
                weights: &weights,
                masks: &none,
                yielding: &none,
                mixed_apart: false,
                free_entries: false,
                hidden,
            };
            let split = drawable_npcs(&ask, npcs.to_vec()).unwrap().split;
            let losses = losses(&ask, &split, &poses).unwrap();
            (split, losses)
        };
        let (_, alone) = split(&[]);
        let (kept, with) = split(&[(0, c(3))]);
        assert!(with[&c(2)] + SEEN_PAID < alone[&c(2)], "{with:?} {alone:?}");
        assert!(!kept.palette_of.contains(&c(3)), "nobody is drawn with it");
        // Behind everybody nobody lives off it.
        assert_eq!(split(&[(4, c(3))]).1, alone);
    }
}
