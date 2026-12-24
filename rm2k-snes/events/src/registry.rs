//! What the compiler numbers while it compiles: the songs and the sound
//! effects, the graphics a route changes to, the troops the battles ask
//! for; and the pictures each map carries.
//!
//! The bytecode carries an index and not a name, and the index is given
//! here the first time something asks for it: so everything that compiles
//! pages for one cartridge has to go through the same registry, in the
//! same order.

use crate::game::{Command, Sound};
use crate::request::PieceSet;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Where what a page asks for plays: a map's audio package, by its index
/// in the cartridge, or the battle's, which is a package of its own that
/// the ROM loads when a battle opens.
///
/// The battle's is not a map: it is **an audio package of its own**, which
/// the ROM loads when opening the battle and unloads when closing it. It
/// goes separately and not ahead of the map's package, and that is
/// measured: the battle song is 18 samples and 51,480 B of ARAM's 64,512, so
/// putting it in map 2's package the 24 effects of that map —49,068 B, which
/// all fit today— dropped almost entirely. With its own package the map pays
/// nothing while there is no battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Package {
    Map(usize),
    Battle,
}

/// What one package asks for: its songs, by index; its effects, by name;
/// and the maps its pages jump to.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Wants {
    pub songs: Vec<usize>,
    pub sounds: Vec<String>,
    pub destinations: Vec<usize>,
}

/// A list of `(key, value)` in the order the keys first appeared.
fn entry<K: PartialEq, V: Default>(list: &mut Vec<(K, V)>, key: K) -> &mut V {
    match list.iter().position(|(k, _)| *k == key) {
        Some(i) => &mut list[i].1,
        None => {
            list.push((key, V::default()));
            &mut list.last_mut().unwrap().1
        }
    }
}

fn push_new<T: PartialEq>(list: &mut Vec<T>, value: T) {
    if !list.contains(&value) {
        list.push(value);
    }
}

/// Each map a package jumps to, with the songs it can carry there.
pub type Jumps = Vec<(usize, Vec<Option<usize>>)>;

/// The songs the `PlayBGM`s ask for and the effects the `PlaySound`s ask
/// for, numbered in the order they appear; and which package asks for what.
///
/// It is the sibling of `Messages`: the bytecode carries an index and not a
/// name, and the compiler is the one that resolves the index. The ROM
/// carries **the first `SONG_TOTAL`**, which are the ones that fit in ARAM:
/// all of them share the samples and the shared bank lives in the SPC700's
/// 64 KB, which are uploaded only once at boot. A higher index is a song
/// that did not fit and does not sound.
///
/// Numbering all of them and not only the ones that fit is what keeps the
/// bytecode from depending on which were chosen. Until 2026-09-06 only one
/// fit and this was already written this way; the day four fit nothing
/// different had to be recompiled.
#[derive(Debug, Clone, Default)]
pub struct Songs {
    pub names: Vec<String>,
    /// And the `PlaySound` effects, the same way: each combination of effect,
    /// volume, tempo and pan is an entry, and the bytecode carries its index.
    /// They live here and not apart because this is what already passes from
    /// compilation to compilation.
    pub sounds: Vec<Sound>,
    /// The package being compiled: what is asked for is noted in its own.
    /// None notes nothing.
    pub current: Option<Package>,
    /// While a body that belongs to no package compiles —`current` None—,
    /// the effects it asks for, if this is Some: a parallel common event's,
    /// which the caller then notes in the packages of the maps where it can
    /// run. See [`Songs::note_sounds`].
    pub loose: Option<Vec<String>>,
    /// And who asks for what: each song and each effect is noted in the
    /// package being compiled, in the order they appear. It is what builds
    /// each map's audio package: see `package_load` in
    /// runtime/audio_package.s. And which ROM maps each one jumps to
    /// —`destinations`, indices into the map table—, which is where it comes
    /// from which song may be playing when a package is loaded: see
    /// `inherited_songs` in rm2k-snes-audio.
    pub per_package: Vec<(Package, Wants)>,
    /// Per package, each song a `PlayBGM` of it turns on, and whether all of
    /// them are right before a jump to another map. A song is an exit song
    /// on a map if **all** its `PlayBGM`s there are: see `exit_songs` in the
    /// converter's `Songs`.
    pub exits: Vec<(Package, Vec<(usize, bool)>)>,
    /// Per package, each map it jumps to and with which song —None is
    /// whatever is playing—.
    pub jumps: Vec<(Package, Jumps)>,
    /// How many effects went into a package, so a page can see whether a
    /// command made one sound.
    pub requested: u64,
    /// The songs a troop page's `PlayBGM` starts, which are also in the
    /// battle's package: they play instead of the battle song and not next
    /// to it, and the cartridge's plan puts them apart so they do not lower
    /// its rate.
    pub troop_songs: Vec<usize>,
    /// The songs a `ChangeSystemBGM` gives the Game Over screen, which go
    /// apart in its package: the screen uploads the one it plays, as the
    /// battle does a `ChangeSystemBGM`'s. See `game_over_audio` in
    /// runtime/bgm_level.s.
    pub game_over_songs: Vec<usize>,
}

impl Songs {
    fn note(&mut self, what: impl FnOnce(&mut Wants)) {
        if let Some(current) = self.current {
            what(entry(&mut self.per_package, current));
        }
    }

    pub fn index(&mut self, name: &str) -> usize {
        if !self.names.iter().any(|n| n == name) {
            self.names.push(name.to_string());
        }
        let i = self.names.iter().position(|n| n == name).unwrap();
        self.note(|w| push_new(&mut w.songs, i));
        i
    }

    pub fn song(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    pub fn dest(&mut self, map: usize) {
        self.note(|w| push_new(&mut w.destinations, map));
    }

    /// Notes a jump from the package being compiled to `dest`: with `song`
    /// if it goes right after a `PlayBGM` of that song, with no branches or
    /// effects in between —the one it surely carries—, or with None if it
    /// carries whatever is playing. The page notes it when it compiles, and
    /// `recalled_destination` that of a `RecallToLocation`, always with None.
    /// See `inherited_songs` in rm2k-snes-audio.
    pub fn jump(&mut self, dest: usize, song: Option<usize>) {
        if let Some(current) = self.current {
            let dests = entry(&mut self.jumps, current);
            push_new(entry(dests, dest), song);
        }
    }

    /// Notes a `PlayBGM` of the song in the package being compiled: `is_exit`
    /// if after it, with no branches or effects in between, the page jumps
    /// to another map. A song is an exit song on a map if **all** its
    /// `PlayBGM`s there are.
    pub fn note_exit(&mut self, song: usize, is_exit: bool) {
        if let Some(current) = self.current {
            let noted = entry(&mut self.exits, current);
            match noted.iter_mut().find(|(s, _)| *s == song) {
                Some((_, e)) => *e = *e && is_exit,
                None => noted.push((song, is_exit)),
            }
        }
    }

    /// The effect's index. Without `in_package` it is not noted in the
    /// package and does not count in `requested`: it only sounds if
    /// something else puts it there —see `route_left_out`—. One that is not
    /// in the package does not sound, so it does not keep a song from being
    /// an exit song.
    pub fn sound(&mut self, sound: Sound, in_package: bool) -> usize {
        if !self.sounds.contains(&sound) {
            self.sounds.push(sound.clone());
        }
        if in_package {
            self.requested += 1;
            let name = sound.0.clone();
            if let (None, Some(loose)) = (self.current, self.loose.as_mut()) {
                push_new(loose, name.clone());
            }
            self.note(|w| push_new(&mut w.sounds, name));
        }
        self.sounds.iter().position(|s| *s == sound).unwrap()
    }

    /// Notes `names` in `package`'s effects, after what its own pages asked
    /// for: those of a body compiled without a package —[`Songs::loose`]—
    /// that can run on that map. Last, so a package too full to carry
    /// everything leaves them out before its own.
    pub fn note_sounds(&mut self, package: Package, names: &[String]) {
        let wants = entry(&mut self.per_package, package);
        for name in names {
            push_new(&mut wants.sounds, name.clone());
        }
    }

    /// What the compiler answers of it: what was asked for, without
    /// what it kept to note it.
    pub fn answer(&self) -> crate::answer::Songs {
        crate::answer::Songs {
            names: self.names.clone(),
            sounds: self.sounds.clone(),
            per_package: self.per_package.clone(),
            exits: self.exits.clone(),
            jumps: self.jumps.clone(),
            troop_songs: self.troop_songs.clone(),
            game_over_songs: self.game_over_songs.clone(),
        }
    }
}

/// The graphics the routes change to with command 34 and the ones actors
/// can be given, numbered in the order they appear.
///
/// Sibling of `Songs` and `Messages`, with a difference that matters: it is
/// **per map**. What the ROM needs from a graphic —its twelve poses and its
/// palette— lives in the sprite bank, and the bank belongs to each map; two
/// maps that change to the same CharSet number it each on their own.
///
/// The bytecode carries the index and not the name, as with songs and maps:
/// the compiler is the one that resolves it, and the ROM does not look at
/// the LCF again.
///
/// `associations` half breaks the "per map", and it is worth understanding
/// why: they are the graphics `ChangeSpriteAssociation` can give an actor,
/// and that **survives the map change** —every time the game uses it, the
/// command is right next to a teleport and what shows is the graphic on the
/// other side—. So its index cannot mean one thing here and another there.
/// It is solved by reserving the first slots of the table of **every** ROM
/// map for them, in the same order: see `associations` in
/// [`crate::indices`], which is the prior pass that gathers them, and the
/// converter's `Pictures.choose`, which is the same pattern.
#[derive(Debug, Clone, Default)]
pub struct Graphics {
    pub pairs: Vec<(String, i32)>,
    /// The graphics that did not fit in [`ROUTE_GFX_MAX`] and were left
    /// out, so the converter can say what was lost.
    pub dropped: Vec<(String, i32)>,
    /// The ones a route gives an **event** —command 34 on anything but the
    /// hero—. The others only the hero ever shows, and the converter can
    /// draw them with the leaders' palette and colours of their own: see
    /// `hero_only` in Wally.
    pub on_events: std::collections::BTreeSet<(String, i32)>,
    /// Whether the table is the one the sprite bank was built with, and a
    /// graphic not in it is dropped instead of added: see
    /// [`Graphics::frozen`].
    pub frozen: bool,
}

/// How many graphics a map's table holds in the ROM: the route carries the
/// index in a byte, and $FF is an actor's "no graphic" —`ACTOR_GFX_NONE`—.
/// It is the same number as `ROUTE_GFX_MAX` in `rm2k-snes-mapdata`, which
/// this crate cannot see; if they disagree, the emission refuses the map
/// instead of losing it silently. A graphic that does not fit is ignored,
/// not the map left out. Until 2026-10-19 it was eight, and Frozen World's
/// plate menu asks for 28: the console's table is now sized by the
/// cartridge's map that asks for most.
pub const ROUTE_GFX_MAX: usize = 255;

impl Graphics {
    pub fn new(associations: &[(String, i32)]) -> Graphics {
        // The associations take the table's first slots in every map; past
        // its end they are dropped too, and noted.
        let kept = associations.len().min(ROUTE_GFX_MAX);
        Graphics {
            pairs: associations[..kept].to_vec(),
            dropped: associations[kept..].to_vec(),
            on_events: Default::default(),
            frozen: false,
        }
    }

    /// The table the scan numbered —the converter built the map's sprite
    /// bank with it—, which the real compilation numbers against without
    /// adding to it. The scan compiles each page without songs or pictures,
    /// so a page can get further here than there: Sunset's map 14 has a
    /// cutscene that the scan stops at its `ShowPicture` and the
    /// compilation gets past, to a graphic after it. With a table of eight
    /// both passes dropped it and nobody saw the difference; since
    /// 2026-10-19, with the table sized by the map, it moved every index
    /// after it. Now it is dropped here, with its warning, as before.
    pub fn frozen(table: &[(String, i32)]) -> Graphics {
        Graphics {
            frozen: true,
            ..Graphics::new(table)
        }
    }

    /// Like [`Graphics::index`], but `None` if the graphic would be past
    /// the table's end: it is not added and it is noted in `dropped`.
    pub fn index_capped(&mut self, charset: &str, index: i32) -> Option<usize> {
        let known = self
            .pairs
            .iter()
            .position(|(c, i)| c == charset && *i == index);
        match known {
            Some(k) if k < ROUTE_GFX_MAX => Some(k),
            None if self.pairs.len() < ROUTE_GFX_MAX && !self.frozen => {
                Some(self.index(charset, index))
            }
            _ => {
                let g = (charset.to_string(), index);
                if !self.dropped.contains(&g) {
                    self.dropped.push(g);
                }
                None
            }
        }
    }

    pub fn index(&mut self, charset: &str, index: i32) -> usize {
        match self
            .pairs
            .iter()
            .position(|(c, i)| c == charset && *i == index)
        {
            Some(k) => k,
            None => {
                self.pairs.push((charset.to_string(), index));
                self.pairs.len() - 1
            }
        }
    }
}

/// The backdrop a troop fights on: a name, or the local one, which is not
/// known until the battle starts —it is the terrain the hero stands on—.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Backdrop {
    Named(String),
    Place,
}

/// The troops the battles ask for, to know which tables to emit.
///
/// Sibling of `Songs`, with a difference that matters: **the bytecode does
/// not depend on it**. `Songs` numbers and the opcode carries the number;
/// here the opcode carries the RM2k id and this only gathers the list, so a
/// registry with other troops inside does not change a single byte of any
/// page. It is what allows compiling a loose page without knowing which
/// tables the cartridge has.
#[derive(Debug, Clone, Default)]
pub struct Troops {
    pub ids: Vec<i32>,
    /// And which backdrop each one fights with, which is the text of the
    /// `EnemyEncounter` itself —`SJBackdropABL04` on map 2— and not
    /// something to look up in the LDB. It goes here and not in a separate
    /// registry because it is a fact of the battle, like the troop. See
    /// `scene.rs` in rm2k-snes-convert.
    pub backdrops: Vec<(i32, Backdrop)>,
}

impl Troops {
    pub fn request(&mut self, number: i32, backdrop: Option<Backdrop>) {
        push_new(&mut self.ids, number);
        if let Some(b) = backdrop {
            if !self.backdrops.iter().any(|(n, _)| *n == number) {
                self.backdrops.push((number, b));
            }
        }
    }
}

/// What a `ShowPicture` shows, as far as the cartridge has to carry it:
/// everything that changes the picture's pixels, and its number.
///
/// * The **position** is in it only for a picture that goes with the
///   screen and is placed by a constant: scaling RM2k's screen to the
///   console's rounds both corners, so the same file comes out a pixel
///   wider or narrower depending on where it is. One placed by variables is
///   converted once, at a corner on the grid; one that goes with the map is
///   not scaled at all.
/// * The **number** is not a matter of pixels, but it is what the console
///   keeps a picture by —see [`Pictures`]—, and the same file shown under two
///   numbers is two pictures for it.
/// * The tone and the transparency are not in it: the console changes them
///   while the picture is shown.
///
/// The scan answers it as this object, and the caller hands it back in the
/// tables of the compile's request with fields of its own after these:
/// [`crate::request::Key`] flattens this one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureKey {
    pub number: i32,
    pub name: String,
    pub zoom: i32,
    pub transparent_color: bool,
    pub map_fixed: bool,
    pub by_variable: bool,
    /// Its centre on RM2k's screen; None if placed by variables.
    pub at: Option<(i32, i32)>,
}

/// The transparency from which the console draws a picture half
/// transparent: `PIC_HALF` in the runtime's picture.s.
pub const HALF_TRANSPARENT: i32 = 25;

/// A picture too big for the sprites, which the cartridge carries as a
/// background layer —BG1 in mode 1, while it is shown—: its key, its entry
/// in the cartridge's table of them, and the centre it was drawn at on
/// RM2k's screen, which is where a `MovePicture` has to leave it sideways.
///
/// The centre is the key's, or, for one that goes with the map —which
/// covers the whole screen, or it would not be here—, the screen's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigPicture {
    pub key: PictureKey,
    pub image: u16,
    pub center: (i32, i32),
    /// Whether the cartridge carries it with a mode 7 texture too, which is
    /// what lets a `MovePicture` zoom it: see [`Pictures::zooms`].
    pub texture: bool,
    /// Whether it is black over the whole screen: the console darkens what
    /// is under it by its transparency and puts up no layer —the runtime's
    /// screen_dim.s—, so one faded out leaves the map to be seen by itself.
    pub dims: bool,
}

/// The pictures of one map: which ones the caller put into its sprite bank,
/// each with the slot the console keeps it in.
///
/// It goes **per map** because the pictures' tiles are part of the map's
/// sprite bank, which is uploaded with the map: the same file shown on two
/// maps is in both. And the caller decides it, because to know whether a
/// picture fits it has to be converted and the bank built. What the
/// compiler is told is the table; a `ShowPicture` whose picture is not in
/// it is accepted without being done, as all of them were until 2026-09-12.
///
/// The first call, the scan, does not have the table yet: it **gathers**
/// what each map's pages and test pages can show, in the order they are
/// met, and that is what the caller converts.
#[derive(Debug, Clone, Default)]
pub struct Pictures {
    /// The pictures, in the order the cartridge numbers them, and each
    /// one's slot.
    pub table: Vec<(PictureKey, u8)>,
    /// The big ones the map can show, which the cartridge carries as a
    /// background layer and not in the map's sprite bank: see
    /// [`BigPicture`].
    pub big: Vec<BigPicture>,
    /// Whether this compilation is gathering instead: then `table` fills up
    /// with every picture met, with slot 0, and nothing is emitted.
    pub gathering: bool,
    /// What the gathering also writes down: each `MovePicture` that the
    /// console could show, as its number and the size it goes to. The caller
    /// gives a big picture shown under that number a mode 7 texture if the
    /// size is not the one it was shown at —see [`BigPicture::texture`]—:
    /// which picture the number names is not known here, and an extra
    /// texture costs only cartridge.
    pub zooms: Vec<(i32, i32)>,
    /// And each `MovePicture` placed by a constant, as its number and the
    /// centre's x it goes to: the caller draws a big picture that the
    /// screen's sides cut where it is shown where such a move of its number
    /// leaves it whole, and the console scrolls it from there. See
    /// `big_for_map` in rm2k-snes-convert.
    pub slides: Vec<(i32, i32)>,
    /// And the centre's y each of those goes to, with its number: the
    /// caller keeps whole a big picture that such a move of its number
    /// scrolls up or down, however tall. See `big_for_map` in
    /// rm2k-snes-convert.
    pub rises: Vec<(i32, i32)>,
    /// And the numbers a `ShowPicture` or a `MovePicture` of the map gives a
    /// tone other than the neutral: the caller gives their pictures a
    /// sprite palette of their own, since the console tones a picture by
    /// toning its palette, and another picture sharing it would be toned
    /// too.
    pub tinted: Vec<i32>,
    /// And the numbers a `ShowPicture` or a `MovePicture` of the map gives a
    /// transparency of [`HALF_TRANSPARENT`] or more —a fade out too, which
    /// passes through the half—: the console mixes only the objects of
    /// sprite palettes 4 to 7, so the caller never puts their pictures in a
    /// character's palette, which may be under 4. See `lend_of` in
    /// rm2k-snes-convert.
    pub translucent: Vec<i32>,
    /// The small pictures of the cartridge's table of the common events
    /// compiled without a map —see [`CommonPicture`]—: in the registry of a
    /// body, those of its set. Looked up after the map's own.
    pub common: Vec<CommonPicture>,
    /// In the registry of a map, the common events whose shared bodies show
    /// and move every picture they name without it, with the cartridge's: a
    /// page need not paste one for its pictures. See `commons::Plan`.
    pub in_bodies: BTreeSet<i32>,
    /// And in a body's, the other sets' —see [`Pictures::of_set`]—: what an
    /// `ErasePicture` of a number some other set shows takes down too, if
    /// that set's is the one up. A number is the whole game's in RM2k.
    pub other_sets: Vec<CommonPicture>,
    /// And in a body's, the numbers its own `ShowPicture`s show big: a
    /// `MovePicture` of one moves the big picture too, and not only the
    /// small one of its set under the same number. See [`Pictures::of_set`].
    pub own_big: BTreeSet<i32>,
    /// The pictures of `table`, by their image, that go with the map though
    /// their `ShowPicture` says the screen: each one the part of a drawing
    /// whose rest the map carries —see `map_pictures` in
    /// rm2k-snes-convert—, which has to stay where that rest is.
    pub with_map: Vec<u8>,
    /// And those that go with the map because RM2k shows them where its map
    /// is: placed by the same variables as a picture under their number
    /// that goes with the map, on a map RM2k never scrolls —see
    /// `screen_on_map` in rm2k-snes-convert—. Unlike `with_map`'s they
    /// move, as RM2k moves a picture that goes with the screen.
    pub screen_on_map: Vec<u8>,
    /// And those the console draws as a band of BG2 and not as objects
    /// —`band.s` in the runtime—, which have no half transparency: for the
    /// report, see [`crate::transparencies`].
    pub bands: Vec<u8>,
    /// The pictures the map has drawn into it, or lost for the one it has
    /// under that number, by number and lowercase name: showing one is
    /// nothing but taking down what was up under its number.
    pub in_the_map: BTreeSet<(i32, String)>,
    /// The map's veil, if it has one: see [`Veil`].
    pub veil: Option<Veil>,
    /// The common events that draw one big picture with pieces over it:
    /// all of them, for what erases their backdrop, and in `own_pieces` the
    /// one whose body this is. See [`PieceSet`].
    pub pieces: Vec<PieceSet>,
    pub own_pieces: Option<usize>,
    /// Every map's registry, by its id, for the pages that jump to one: see
    /// [`Pictures::land`]. Empty where nothing jumps.
    pub elsewhere: Rc<BTreeMap<i32, Pictures>>,
    /// After a jump, the registry the page had before it.
    pub(crate) home: Option<Box<Pictures>>,
    /// While gathering, what the pages show after jumping to each map: that
    /// map has to carry them too.
    pub landed: BTreeMap<i32, Pictures>,
    /// And the same pictures, for this one: none is in its `table`, since it
    /// is not here that they are shown, but the big ones are judged by the
    /// commands of the page that shows them.
    pub away: Vec<PictureKey>,
}

/// A map's veil: a translucent picture over the whole screen, which the
/// console draws as BG2 blended with the map —see `veil_for_map` in
/// rm2k-snes-convert and `runtime/veil.s`—. Its number and its name, which
/// every `ShowPicture` of it carries whatever its place, and half its size on
/// the console's screen, from which its scroll is counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Veil {
    pub number: i32,
    pub name: String,
    pub half: (i32, i32),
}

/// A small picture of a common event compiled without a map: an entry of
/// the cartridge's table of them, which every map shares, so a body
/// compiled once names it by the same `image` on every map —with bit 7 set,
/// which no map's own table reaches—, in a `slot` of the top ones. Its
/// tiles go up to VRAM when it is shown, beside the map's bank, with the
/// rest of its `set`: the pictures of the common events that can be up
/// together. See `common_pictures` in rm2k-snes-convert and
/// `runtime/picture_common.s`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonPicture {
    pub key: PictureKey,
    pub image: u8,
    pub slot: u8,
    pub set: usize,
}

/// The bit of an `OP_PICTURE`'s image that makes it a common event's: see
/// [`CommonPicture`].
pub const PICTURE_COMMON: u8 = 0x80;

impl Pictures {
    /// A registry that gathers.
    pub fn gathering() -> Pictures {
        Pictures {
            table: Vec::new(),
            big: Vec::new(),
            gathering: true,
            zooms: Vec::new(),
            slides: Vec::new(),
            rises: Vec::new(),
            tinted: Vec::new(),
            translucent: Vec::new(),
            common: Vec::new(),
            in_bodies: BTreeSet::new(),
            other_sets: Vec::new(),
            own_big: BTreeSet::new(),
            with_map: Vec::new(),
            screen_on_map: Vec::new(),
            bands: Vec::new(),
            in_the_map: BTreeSet::new(),
            veil: None,
            pieces: Vec::new(),
            own_pieces: None,
            elsewhere: Rc::default(),
            home: None,
            landed: BTreeMap::new(),
            away: Vec::new(),
        }
    }

    /// How many jumps the page has made since its own registry.
    pub fn jumps(&self) -> usize {
        self.home.as_ref().map_or(0, |h| 1 + h.jumps())
    }

    /// The page jumped to map `to`, and **what it shows there is that map's**:
    /// a small picture's `OP_PICTURE` names an entry of the loaded map's
    /// table, and a veil is the map's that has it. Until 2026-12-23 they were
    /// named in the table of the map the page was on: The Longing Ribbon's
    /// start, on map 43, jumps to the road of its credits, map 1, and the
    /// house behind the title, map 1's veil, was a big picture of map 43's
    /// that hid the tinted road.
    ///
    /// But a big one is its own map's, unless map `to` has it in its sprite
    /// bank, as its veil or drawn into it: those are the cartridge's, the same
    /// everywhere, and what the page that shows it does with it is what says
    /// how it goes —over black, or black with a hole—. On a map the cartridge
    /// does not carry nothing changes.
    pub fn land(&mut self, to: i32) {
        let Some(there) = self.elsewhere.get(&to) else {
            return;
        };
        let mut there = Pictures {
            elsewhere: self.elsewhere.clone(),
            ..there.clone()
        };
        let has = |key: &PictureKey| {
            there.table.iter().any(|(k, _)| k == key)
                || (there.veil.as_ref()).is_some_and(|v| {
                    v.number == key.number && v.name.eq_ignore_ascii_case(&key.name)
                })
                || there
                    .in_the_map
                    .contains(&(key.number, key.name.to_lowercase()))
        };
        let own: Vec<BigPicture> = (self.big.iter())
            .filter(|b| !has(&b.key))
            .cloned()
            .collect();
        there.big.retain(|b| !own.iter().any(|o| o.key == b.key));
        there.big.extend(own);
        there.home = Some(Box::new(std::mem::take(self)));
        *self = there;
    }

    /// Back to the registry of `jumps` jumps: see [`Pictures::land`].
    pub fn back(&mut self, jumps: usize) {
        while self.jumps() > jumps {
            if let Some(home) = self.home.take() {
                *self = *home;
            }
        }
    }

    /// Everything `other` gathered, once.
    pub fn gather_all(&mut self, other: &Pictures) {
        for (key, _) in &other.table {
            self.gather(key.clone());
        }
        for &(n, zoom) in &other.zooms {
            self.gather_zoom(n, zoom);
        }
        for &(n, x) in &other.slides {
            self.gather_slide(n, x);
        }
        for &(n, y) in &other.rises {
            self.gather_rise(n, y);
        }
        for &n in &other.tinted {
            self.gather_tinted(n);
        }
        for &n in &other.translucent {
            self.gather_translucent(n);
        }
    }

    /// The registry the body of common event `number` is compiled with.
    pub fn of_common(self, number: i32) -> Pictures {
        let own_pieces = self.pieces.iter().position(|s| s.common == number);
        Pictures { own_pieces, ..self }
    }

    /// The registry a body of `set` is compiled with: the same but for the
    /// common pictures, which are only that set's —none without a set—;
    /// the other sets' go to `other_sets`, for its erases. `commands` are the
    /// body's, for which numbers it shows big.
    pub fn of_set(&self, set: Option<usize>, commands: &[Command]) -> Pictures {
        let (common, other_sets) = self
            .common
            .iter()
            .cloned()
            .partition(|c| Some(c.set) == set);
        let own_big = commands
            .iter()
            .filter_map(crate::compile::picture_key)
            .filter(|key| self.big_of(key).is_some())
            .map(|key| key.number)
            .collect();
        Pictures {
            common,
            other_sets,
            own_big,
            // The veil is the map's, and a body runs on any map.
            veil: None,
            ..self.clone()
        }
    }

    /// The big picture `key` is, if the cartridge carries it as one.
    pub fn big_of(&self, key: &PictureKey) -> Option<&BigPicture> {
        self.big.iter().find(|b| b.key == *key)
    }

    /// Whether a big picture can be up under `number`: what an
    /// `ErasePicture` of it takes down.
    pub fn any_big(&self, number: i32) -> bool {
        self.numbered_big(number).next().is_some()
            || self.pieces.iter().any(|s| s.backdrop.number == number)
    }

    /// The big pictures shown under `number`.
    pub fn numbered_big(&self, number: i32) -> impl Iterator<Item = &BigPicture> {
        self.big.iter().filter(move |b| b.key.number == number)
    }

    /// The image and the slot of `key`, if the map carries it, or else if
    /// it is one of the common pictures.
    pub fn image(&self, key: &PictureKey) -> Option<(u8, u8)> {
        self.table
            .iter()
            .position(|(k, _)| k == key)
            .map(|i| (i as u8, self.table[i].1))
            .or_else(|| {
                self.common
                    .iter()
                    .find(|c| c.key == *key)
                    .map(|c| (c.image, c.slot))
            })
    }

    /// The pictures shown under `number`, each with its slot, the map's
    /// first and then the common ones: what a `MovePicture` or an
    /// `ErasePicture` can be acting on, since in RM2k the number is all that
    /// ties them to their `ShowPicture`.
    pub fn numbered(&self, number: i32) -> impl Iterator<Item = (&PictureKey, u8)> {
        self.table
            .iter()
            .map(|(k, s)| (k, *s))
            .chain(self.common.iter().map(|c| (&c.key, c.slot)))
            .filter(move |(k, _)| k.number == number)
    }

    /// Gathers `key`, once.
    pub fn gather(&mut self, key: PictureKey) {
        if !self.table.iter().any(|(k, _)| *k == key) {
            self.table.push((key, 0));
        }
    }

    /// Gathers a move of `number` to `zoom` percent, once.
    pub fn gather_zoom(&mut self, number: i32, zoom: i32) {
        if !self.zooms.contains(&(number, zoom)) {
            self.zooms.push((number, zoom));
        }
    }

    /// Gathers a move of `number` to the centre's `x`, once.
    pub fn gather_slide(&mut self, number: i32, x: i32) {
        if !self.slides.contains(&(number, x)) {
            self.slides.push((number, x));
        }
    }

    /// Gathers a move of `number` to the centre's `y`, once.
    pub fn gather_rise(&mut self, number: i32, y: i32) {
        if !self.rises.contains(&(number, y)) {
            self.rises.push((number, y));
        }
    }

    /// Gathers that `number` is toned, once.
    pub fn gather_tinted(&mut self, number: i32) {
        if !self.tinted.contains(&number) {
            self.tinted.push(number);
        }
    }

    /// Gathers that `number` goes translucent, once.
    pub fn gather_translucent(&mut self, number: i32) {
        if !self.translucent.contains(&number) {
            self.translucent.push(number);
        }
    }

    pub fn keys(&self) -> Vec<PictureKey> {
        self.table.iter().map(|(k, _)| k.clone()).collect()
    }
}

#[cfg(test)]
mod graphics_cap_tests {
    use super::*;

    #[test]
    fn the_graphics_past_the_table_are_dropped_and_noted() {
        let mut g = Graphics::default();
        for k in 0..ROUTE_GFX_MAX {
            assert_eq!(g.index_capped("A", k as i32), Some(k));
        }
        assert_eq!(
            g.index_capped("A", 3),
            Some(3),
            "a known one still resolves"
        );
        assert_eq!(g.index_capped("B", 0), None);
        assert_eq!(g.index_capped("B", 0), None);
        assert_eq!(g.pairs.len(), ROUTE_GFX_MAX, "the table did not grow");
        assert_eq!(g.dropped, vec![("B".to_string(), 0)], "noted once");
    }

    #[test]
    fn a_frozen_table_numbers_against_it_and_does_not_grow() {
        let scanned = vec![("A".to_string(), 0), ("B".to_string(), 1)];
        let mut g = Graphics::frozen(&scanned);
        assert_eq!(g.index_capped("B", 1), Some(1));
        assert_eq!(
            g.index_capped("C", 2),
            None,
            "the sprite bank does not have it"
        );
        assert_eq!(g.pairs, scanned);
        assert_eq!(g.dropped, vec![("C".to_string(), 2)]);
    }
}

#[cfg(test)]
mod landing_tests {
    use super::*;

    fn key(number: i32, name: &str) -> PictureKey {
        PictureKey {
            number,
            name: name.to_string(),
            ..Default::default()
        }
    }

    /// After a jump a small picture is the other map's, a big one is still
    /// the page's unless that map has it as something else, and going back
    /// brings everything back.
    #[test]
    fn a_page_that_jumps_shows_the_other_map_s_pictures() {
        let big = |number, name| BigPicture {
            key: key(number, name),
            image: 5,
            center: (160, 120),
            texture: false,
            dims: false,
        };
        let there = Pictures {
            table: vec![(key(1, "Theirs"), 0), (key(1, "Card"), 0)],
            big: vec![BigPicture {
                image: 9,
                ..big(5, "Hole")
            }],
            veil: Some(Veil {
                number: 3,
                name: "House".to_string(),
                half: (128, 112),
            }),
            ..Pictures::default()
        };
        let mut here = Pictures {
            table: vec![(key(1, "Card"), 2), (key(2, "Mine"), 1)],
            big: vec![big(3, "house"), big(4, "Night"), big(5, "Hole")],
            elsewhere: Rc::new(BTreeMap::from([(7, there)])),
            ..Pictures::default()
        };
        here.land(9);
        assert_eq!(here.jumps(), 0, "a map nobody carries");
        here.land(7);
        assert_eq!(here.image(&key(1, "Card")), Some((1, 0)));
        assert_eq!(here.image(&key(2, "Mine")), None);
        assert!(here.big_of(&key(4, "Night")).is_some());
        assert!(here.big_of(&key(3, "house")).is_none(), "a veil there");
        let holes: Vec<u16> = here.numbered_big(5).map(|b| b.image).collect();
        assert_eq!(holes, [5], "as the page that shows it has it");
        here.land(7);
        assert_eq!(here.jumps(), 2);
        here.back(0);
        assert_eq!(here.image(&key(1, "Card")), Some((0, 2)));
        assert_eq!(here.big.len(), 3);
    }
}
