//! A map's events as the compiler sees them, and the pages the ROM needs
//! to resolve them.

use crate::answer;
use crate::codes::*;
use crate::compile::{
    compile_page, decision_key, instructions, sound_index, Ctx, Indices, ROUTE_HERO,
    ROUTE_THIS_EVENT,
};
use crate::fail::{Bad, Result, Step, Stop};
use crate::game::{Command, Map, Page};
use crate::losses::Origin;
use crate::request::Carried;
use crate::route::{self, Extra};
use rm2k_rules::picture::Up;
use rm2k_snes_bytecode::events::{CALL_LEVELS, OP_DONE, OP_ROUTE};

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// How a `TileSubstitution` translates to the ROM's blocks, which the caller
/// resolved —it depends on how the map's blocks ended up, which is the
/// console's business—: per `(upper layer, old tile, new tile)`, the
/// `(old block, new block)` pairs, or None if it cannot be expressed.
/// Per `(upper layer, old tile, new tile)`, the pairs of blocks or None.
pub type SubstitutionTable = HashMap<(bool, i64, i64), Option<Vec<(i64, i64)>>>;

#[derive(Debug, Default)]
pub struct Substitutions {
    pub table: SubstitutionTable,
    /// Which ones some page asked for: the caller keeps count of the keys
    /// those use, which is a table of the ROM with a cap.
    pub asked: RefCell<Vec<(bool, i64, i64)>>,
}

impl Substitutions {
    pub fn pairs(&self, upper: bool, old: i64, new: i64) -> Step<Option<Vec<(i64, i64)>>> {
        let key = (upper, old, new);
        let Some(pairs) = self.table.get(&key) else {
            return Err(Stop::Fatal(Bad::new(format!(
                "a TileSubstitution {key:?} the request did not resolve"
            ))));
        };
        if !self.asked.borrow().contains(&key) {
            self.asked.borrow_mut().push(key);
        }
        Ok(pairs.clone())
    }
}

/// What is the same for every page of a map.
#[derive(Debug, Default)]
struct Shared {
    /// RM2k's event id to its index in the ROM's table. **They are not the
    /// same**: many maps have gaps in the numbering.
    indices: HashMap<i32, usize>,
    /// Each event's pages' commands, for `CallEvent` where it still pastes
    /// —a parallel page's, after a jump to another map—. The pages go and
    /// not their commands because the number the call brings is the page's,
    /// and in RM2k it starts at one.
    pages: HashMap<i32, Vec<Vec<Command>>>,
    /// Which graphic each one is drawn with on its first page: two with the
    /// same share a palette on the console, and flash together. On the
    /// console the flash is done on the character's palette, so two events
    /// with the same graphic would flash together: see `FlashSprite` in
    /// `compile_command`.
    graphic: HashMap<i32, (String, i32)>,
    /// Whether it is a map's: the default is the events of a map the
    /// compiler does not know —see `MapEvents::after_jump`—.
    known: bool,
}

/// The map's events, pointed at the page being compiled.
///
/// It exists for a reason that was measured and is paid dearly otherwise:
/// **RM2k's event id is not the index in the ROM's table**. 39 maps of the
/// game have gaps in the numbering —events deleted in the editor— so a
/// route aimed at id 8 would move whichever is eighth in the list, which can
/// be any other. The translation is done here, once, and the bytecode never
/// sees an RM2k id again.
#[derive(Debug, Clone)]
pub struct MapEvents {
    shared: Rc<Shared>,
    /// The event that owns the page: whom "this event" is. None if nobody:
    /// after a jump, and in the copies of the common events.
    pub owner: Option<i32>,
    /// Which variables some page condition of the map looks at: a write to
    /// one of them asks for the refresh. None is "not known" —after the page
    /// jumped to another map, or in a common event— and the game's answer is
    /// asked instead: see `refresh` in the compiler.
    ///
    /// It is `Game_Map::RefreshEvent`'s `map_cache`, which is filled with
    /// each page's `pg.condition.variable_id`. `refresh` in the compiler
    /// reads it. Measured over the 328 maps: at most **one** per map, and
    /// 314 have none.
    pub watched: Option<Rc<HashSet<i32>>>,
    /// Which map it belongs to, to know when a page leaves it: see
    /// `after_jump`.
    pub map_id: i32,
    /// How a `TileSubstitution` translates to ROM block pairs. The converter
    /// sets it on the map, because it depends on how the blocks ended up
    /// —which is the console's business— and not on RM2k. Without it the
    /// command does not compile, which is what happens in any ROM built
    /// without going through the converter.
    ///
    /// None after a jump: the blocks there are another map's.
    pub substitutions: Option<Rc<Substitutions>>,
    /// Whether the page already jumped to another map. Then "this event" is
    /// nobody: `Game_Interpreter_Map::OnMapChange` puts 0 in every frame's
    /// event id, which is what `EraseEvent` looks at.
    pub jumped: bool,
    /// Whether the page is on this map for certain at the command being
    /// compiled, and not only on one of its ways there: see
    /// [`rm2k_rules::whereabouts`]. On its own map what it names is compiled
    /// either way; on another, only with this.
    pub sure: bool,
    /// Whether the commands are a common event's, pasted into the page that
    /// calls it. In RM2k a common event's frame has no event —
    /// `GetThisEventId` is 0 there— and `EraseEvent` does nothing; the rest
    /// of the "this event"s resolve to the caller, as they always have.
    /// [`MapEvents::for_event`] clears it: a called map event's page is its
    /// own again.
    pub in_common: bool,
    /// Whether the frame runs on the interpreter that owns the call stack,
    /// the foreground's. A parallel page's does not —the ROM has one stack,
    /// and a parallel that waited inside a call would hold it across frames
    /// while the foreground runs—, so it **pastes** what it calls, as every
    /// page did until 2026-10-15: see [`MapEvents::pasting`] and
    /// `compile_call`.
    pub stack: bool,
    /// Each page's index in the ROM's page table, by `(event id, page
    /// number from 1)`: what `OP_CALL_PAGE` carries. It is the position the
    /// page gets in [`map_pages`]'s list, which skips the events left out
    /// whole —see [`left_out`]—, so [`map_pages`] rebuilds it before
    /// compiling with [`MapEvents::without`]; as built here no event is left
    /// out, which is right for every map a test builds and off by the
    /// left-out events for the scan's single pages and the culprits, whose
    /// bytes nobody runs.
    pub table: Rc<HashMap<(i32, i32), u16>>,
    /// The calls to a page of this map that were compiled as calls, with
    /// where each was made: after every page is compiled, the ones whose
    /// callee has no code are noted as skipped, which is what the console
    /// does with them. See [`map_pages`].
    pub page_calls: Rc<RefCell<Vec<PageCall>>>,
    /// The panoramas the map carries, in the order the bytecode numbers
    /// them —see `Request::panoramas`—; empty if it carries none or only
    /// its own. The converter sets it, as it does the substitutions.
    pub panoramas: Rc<Vec<Carried>>,
    /// The pictures the page put up and took down before the command being
    /// compiled, which say which of a panorama's drawings a `ChangePBG`
    /// shows: see [`Carried`].
    pub up: Up,
    /// The ChipSets the map can be drawn with, in the order the bytecode
    /// numbers them: its own first, then the variants the converter made of
    /// it over its grid —see `Request::tilesets`—; empty if it has none.
    /// The converter sets it, as it does the panoramas.
    pub tilesets: Rc<Vec<i32>>,
    /// Whether the page being compiled starts with no face: one the player
    /// starts —talking, touching— or an autostart, which nothing calls. The
    /// console clears the face when a foreground page starts, as RPG_RT
    /// does, so its boxes before its first `ChangeFaceGraphic` are laid out
    /// for the whole line. See [`faceless_pages`] and `judged_page`.
    pub faceless: bool,
    /// The other maps of the cartridge, for a page that jumps to one: see
    /// [`MapEvents::after_jump`]. Empty unless the caller gives it, and then
    /// an event named after a jump is nobody.
    pub atlas: Rc<Atlas>,
}

/// A `CallEvent` to a page of the map, compiled as `OP_CALL_PAGE`: the
/// frames the compiler was in, with the call's command, and the callee.
#[derive(Debug, Clone)]
pub struct PageCall {
    pub path: Vec<(Origin, Option<usize>)>,
    pub event: i32,
    pub page: i32,
}

/// The pages of `map` that start with no face, by `(event id, page number
/// from 1)`: those the player starts —talking, touching, the event's
/// touch— and the autostart ones, which no `CallEvent` of the map's pages
/// or of a common event may call. The console clears the face when a
/// foreground page starts and when it ends, as RPG_RT does
/// —`OnFinishStackFrame`, see `face_forget` in the runtime—, so their boxes
/// before a `ChangeFaceGraphic` of their own show no face, and are laid out
/// for the whole line: `Ctx::box_faced`. A called page runs inside its
/// caller and inherits its face, so it keeps the guess that it has one; a
/// call whose target this cannot tell —by variables, or "this event" in a
/// common event, which is whoever called it— leaves every page with it.
/// Until 2026-12-15 every page did: Zounds', Desert Nightmare's, Dooms 2's
/// and Vampires Dawn's boxes of such pages wrapped at 168 pixels, next to
/// no face, where RPG_RT fills 240.
pub fn faceless_pages(game: &crate::game::Game, map: &Map) -> HashSet<(i32, i32)> {
    let mut called: HashSet<(i32, i32)> = HashSet::new();
    // A call to a page of this map: `Some` with the event and the page, or
    // `None` if it could be any.
    let target = |c: &Command, me: Option<i32>| -> Option<Option<(i32, i32)>> {
        if c.code != CALL_EVENT || c.p(0) == Some(0) {
            return None;
        }
        let (Some(1), Some(event), Some(page)) = (c.p(0), c.p(1), c.p(2)) else {
            return Some(None);
        };
        let event = if event == ROUTE_THIS_EVENT {
            me
        } else {
            Some(event as i32)
        };
        Some(event.map(|e| (e, page as i32)))
    };
    let lists = map
        .events
        .iter()
        .flat_map(|e| e.pages.iter().map(move |p| (Some(e.id), &p.commands)))
        .chain(game.common_events.values().map(|c| (None, &c.commands)));
    for (me, commands) in lists {
        for c in commands {
            match target(c, me) {
                None => {}
                Some(Some(page)) => {
                    called.insert(page);
                }
                Some(None) => return HashSet::new(),
            }
        }
    }
    map.events
        .iter()
        .flat_map(|e| {
            e.pages.iter().enumerate().filter_map(move |(k, p)| {
                matches!(
                    p.trigger,
                    TRIGGER_ACTION | TRIGGER_TOUCH_HERO | TRIGGER_COLLISION | TRIGGER_AUTOSTART
                )
                .then_some((e.id, k as i32 + 1))
            })
        })
        .filter(|page| !called.contains(page))
        .collect()
}

/// Each page's index in the ROM's page table, by `(event id, page number
/// from 1)`, with the events in `left_out` having none: the position
/// [`map_pages`] gives it.
fn page_table(map: &Map, left_out: &HashSet<i32>) -> HashMap<(i32, i32), u16> {
    let mut table = HashMap::new();
    let mut index: u16 = 0;
    for event in &map.events {
        if left_out.contains(&event.id) {
            continue;
        }
        for k in 1..=event.pages.len() as i32 {
            table.insert((event.id, k), index);
            index = index.saturating_add(1);
        }
    }
    table
}

impl Shared {
    fn of(map: &Map) -> Shared {
        let indices = map
            .events
            .iter()
            .enumerate()
            .map(|(n, e)| (e.id, n))
            .collect();
        let pages = map
            .events
            .iter()
            .map(|e| (e.id, e.pages.iter().map(|p| p.commands.clone()).collect()))
            .collect();
        let graphic = map
            .events
            .iter()
            .filter_map(|e| {
                let p = e.active_page()?;
                (!p.character_name.is_empty())
                    .then(|| (e.id, (p.character_name.clone(), p.character_index)))
            })
            .collect();
        Shared {
            indices,
            pages,
            graphic,
            known: true,
        }
    }
}

/// Every map of the cartridge's [`Shared`], by id: what a page that jumped
/// to another map names its events against. See [`MapEvents::after_jump`].
#[derive(Debug, Default)]
pub struct Atlas {
    shared: HashMap<i32, Rc<Shared>>,
    /// The panoramas each carries, as [`MapEvents::panoramas`].
    panoramas: HashMap<i32, Rc<Vec<Carried>>>,
}

impl Atlas {
    /// The maps as the console loads them: with the events a test adds, so
    /// an id is the index the destination's own pages number it at.
    pub fn new<'m>(maps: impl IntoIterator<Item = &'m Map>) -> Atlas {
        Atlas {
            shared: maps
                .into_iter()
                .map(|m| (m.id, Rc::new(Shared::of(m))))
                .collect(),
            panoramas: HashMap::new(),
        }
    }

    /// The same, with the panoramas each map carries: `Request::panoramas`.
    pub fn with_panoramas<'m>(
        self,
        panoramas: impl IntoIterator<Item = (&'m i32, &'m Vec<Carried>)>,
    ) -> Atlas {
        Atlas {
            panoramas: panoramas
                .into_iter()
                .map(|(&m, list)| (m, Rc::new(list.clone())))
                .collect(),
            ..self
        }
    }
}

impl MapEvents {
    pub fn new(map: &Map, substitutions: Option<Rc<Substitutions>>) -> MapEvents {
        let table = Rc::new(page_table(map, &HashSet::new()));
        let watched = map
            .events
            .iter()
            .flat_map(|e| e.pages.iter())
            .filter_map(|p| p.condition.variable.map(|(v, _, _)| v))
            .collect();
        MapEvents {
            shared: Rc::new(Shared::of(map)),
            atlas: Rc::new(Atlas::default()),
            owner: None,
            watched: Some(Rc::new(watched)),
            map_id: map.id,
            substitutions,
            jumped: false,
            sure: true,
            in_common: false,
            stack: true,
            table,
            page_calls: Rc::new(RefCell::new(Vec::new())),
            panoramas: Rc::new(Vec::new()),
            up: Up::default(),
            tilesets: Rc::new(Vec::new()),
            faceless: false,
        }
    }

    /// The same, carrying `panoramas`: see [`MapEvents::panoramas`].
    pub fn with_panoramas(self, panoramas: Rc<Vec<Carried>>) -> MapEvents {
        MapEvents { panoramas, ..self }
    }

    /// The same, carrying `tilesets`: see [`MapEvents::tilesets`].
    pub fn with_tilesets(self, tilesets: Rc<Vec<i32>>) -> MapEvents {
        MapEvents { tilesets, ..self }
    }

    /// The same, carrying `atlas`: see [`MapEvents::atlas`].
    pub fn with_atlas(self, atlas: Rc<Atlas>) -> MapEvents {
        MapEvents { atlas, ..self }
    }

    /// The same, with the page table as the ROM gets it: without the events
    /// `left_out` names. See [`MapEvents::table`].
    pub fn without(&self, map: &Map, left_out: &HashSet<i32>) -> MapEvents {
        MapEvents {
            table: Rc::new(page_table(map, left_out)),
            ..self.clone()
        }
    }

    /// [`MapEvents::without`] the events [`map_pages`] leaves out whole, as
    /// it decides them: for the pages compiled apart from it that run on
    /// the map —a test page, the scan's single pages, the culprits'—.
    pub fn numbered(&self, map: &Map, indices: &Indices) -> MapEvents {
        let left_out = map
            .events
            .iter()
            .filter(|e| left_out_why(indices, e).is_some())
            .map(|e| e.id)
            .collect();
        self.without(map, &left_out)
    }

    /// The same, for a page that runs on a parallel interpreter: it pastes
    /// what it calls. See [`MapEvents::stack`].
    pub fn pasting(&self) -> MapEvents {
        MapEvents {
            stack: false,
            ..self.clone()
        }
    }

    /// Where page `page` —from 1— of event `event` is in the ROM's page
    /// table, if the event is in it.
    pub fn page_slot(&self, event: i32, page: i32) -> Option<u16> {
        self.table.get(&(event, page)).copied()
    }

    /// Whether this event draws with the same graphic as another one.
    pub fn shares_graphic(&self, who: Option<i32>) -> bool {
        let Some(which) = who.and_then(|w| self.shared.graphic.get(&w)) else {
            return false;
        };
        self.shared.graphic.values().filter(|g| *g == which).count() > 1
    }

    /// The same, for a page of `event`. **The copies of the common events
    /// are common events still**: RM2k runs one on a frame with no event, so
    /// "this event" is nobody there —a route does nothing, its cell is 0— and
    /// `EraseEvent` erases nobody. Until 2026-12-21 it was the copy itself.
    pub fn for_event(&self, event: i32) -> MapEvents {
        let copy = event == crate::COPY_EVENT;
        MapEvents {
            owner: (!copy).then_some(event),
            in_common: copy,
            faceless: false,
            ..self.clone()
        }
    }

    /// The same, for a page that starts with no face: see
    /// [`MapEvents::faceless`].
    pub fn starting_faceless(self, faceless: bool) -> MapEvents {
        MapEvents { faceless, ..self }
    }

    /// The same, for a common event's commands pasted in: see `in_common`.
    pub fn in_a_common(&self) -> MapEvents {
        MapEvents {
            in_common: true,
            ..self.clone()
        }
    }

    /// The same, for what the page does **after jumping to another map**,
    /// `to`, or to one the compiler cannot know when None: it keeps running
    /// there, and which variables the pages there look at cannot be known
    /// from here, so every write asks for a refresh. And the blocks there
    /// are not these: a substitution after the jump would talk about the new
    /// map's tiles and the translation is the old one's.
    ///
    /// **An event named by id is the destination's**: RM2k looks every one
    /// up on the map it is on —`Game_Interpreter::GetCharacter` asks
    /// `Game_Map::GetEvent`—, so a `CallEvent`, a `MoveEvent` or a
    /// `ControlVars` of an event's cell after the jump names the event with
    /// that id **there**, at the index the destination's table gives it.
    /// Until 2026-12-15 they were translated against the page's own map: The
    /// Longing Ribbon's start, which jumps and calls each scene's event on
    /// the other side, called nothing or the wrong one and went round in
    /// the black. On a map the compiler does not know —a jump whose
    /// destination is not a constant, or a caller that gave no `atlas`— no
    /// id names anybody. And "this event" is nobody either:
    /// `Game_Interpreter_Map::OnMapChange` puts 0 in every frame's event id.
    ///
    /// Which commands are after the jump is not their place in the list: the
    /// `else` of a branch that jumped is not. The compiler asks
    /// [`crate::landings::Followed`] for each.
    ///
    /// A **parallel** page does not keep running there: it goes on in the
    /// same frame, on this map, until it waits or ends, and the new map's
    /// load ends it —`op_teleport` in the runtime—. For it the event ids are
    /// right as they are, and the rest of this is only cautious.
    ///
    /// The panoramas are the destination's too. What the page did with the
    /// pictures there is the caller's to say, in `up`.
    pub fn after_jump(&self, to: Option<i32>) -> MapEvents {
        let mut out = MapEvents {
            watched: None,
            substitutions: None,
            jumped: true,
            ..self.clone()
        };
        if self.stack {
            out.shared = to
                .and_then(|m| self.atlas.shared.get(&m).cloned())
                .unwrap_or_default();
            out.panoramas = to
                .and_then(|m| self.atlas.panoramas.get(&m).cloned())
                .unwrap_or_default();
            out.owner = None;
            // No map is numbered 0 in RM2k: from a map not known, a jump to
            // any one is a jump.
            out.map_id = to.unwrap_or(0);
        }
        out
    }

    /// The same, there for certain or not: see [`MapEvents::sure`]. If not,
    /// what another map's pages look at counts too, as after a jump: a
    /// refresh too many shows nothing, and one too few leaves a page that
    /// should have changed. A parallel page never goes on there.
    pub fn there(self, sure: bool) -> MapEvents {
        let watched = self.watched.clone().filter(|_| sure || !self.stack);
        MapEvents {
            sure,
            watched,
            ..self
        }
    }

    /// Whether the compiler knows the map's events: see
    /// [`MapEvents::after_jump`].
    pub fn known(&self) -> bool {
        self.shared.known
    }

    /// Each event's RM2k id, by its index in the ROM's table, or 0, nobody,
    /// for the ones the cartridge added —the test pages' and the copies' of
    /// the common events, [`crate::COPY_EVENT`]—; None on a map the compiler
    /// does not know.
    pub fn ids(&self) -> Option<Vec<i32>> {
        if !self.shared.known {
            return None;
        }
        let mut ids = vec![0; self.shared.indices.len()];
        for (&id, &k) in &self.shared.indices {
            ids[k] = id.max(0);
        }
        Some(ids)
    }

    pub fn pages(&self, event: i32) -> Option<&Vec<Vec<Command>>> {
        self.shared.pages.get(&event)
    }

    /// The commands of page `page` —from 1— of event `event` of map `map`,
    /// this one or another of the cartridge's: see
    /// [`crate::landings::Followed`].
    pub fn page_of(&self, map: i32, event: i32, page: i32) -> Option<&[Command]> {
        let shared = if map == self.map_id {
            &self.shared
        } else {
            self.atlas.shared.get(&map)?
        };
        let pages = shared.pages.get(&event)?;
        Some(&pages.get((page as usize).wrapping_sub(1))?[..])
    }

    /// The target byte of a route: 0 the hero, and an event its index plus
    /// one; None for a vehicle, which this ROM does not have, and for an id
    /// the map does not have. The first cuts the page and the second, in the
    /// commands that ask `nobody` in the compiler, does nothing.
    pub fn route_target(&self, who: i64) -> Option<usize> {
        if who == ROUTE_HERO {
            return Some(0);
        }
        let who = if who == ROUTE_THIS_EVENT {
            self.owner.map(|o| o as i64)
        } else {
            Some(who)
        };
        let who = i32::try_from(who?).ok()?;
        self.shared.indices.get(&who).map(|i| i + 1)
    }
}

/// What triggers a page that the ROM knows how to trigger. The rest of an
/// event's pages are emitted anyway —they are needed to know which one is
/// active— but without code.
///
/// The layer does not count here: every layer triggers from one of the two
/// cells the hero looks at, and the ROM applies their rules —see
/// `queue_by_action` in runtime/action_key.s—. They come from
/// `Game_Player`, and they are opposite on purpose:
///
/// * **The cell in front** —`CheckEventTriggerThere`— only counts the events
///   on the hero's layer. The action key looks there for action pages **and
///   for touch ones**; bumping into it, for touch ones.
/// * **The own cell** —`CheckEventTriggerHere`— only counts the other
///   layers: an event on the hero's layer blocks the way, so he never stands
///   on it. The action key looks there for action pages; stopping on it, for
///   touch ones.
///
/// Until 2026-10-05 a touch page on the hero's layer was left without code,
/// because "he would never get to step on it": true, but RM2k fires it from
/// the cell in front, with the action key and with a bump —measured in the
/// original runtime with a shopkeeper standing in his doorway, whose touch
/// page is the one that opens his shop—.
///
/// **Turning toward the hero does not stop the page.** Until 2026-09-08 it
/// did, and that cost **1572 action pages across 1224 events on 220 maps**:
/// half the game's NPCs could not be used. Since 2026-09-11 the event also
/// turns for real: see `turns`.
///
/// **The event's touch —`Trigger_collision`, 2— since 2026-10-14.** From
/// the hero's side it is touch: the two cells and the action key ask for
/// both. And it adds one way of its own: the event on the hero's layer that
/// tries to step onto the hero's cell and cannot —`Game_Event::Move` and
/// its `CheckCollisonOnMoveFailure`—, which is how ABL's Agency guard on
/// map 105 starts his battle. Until then its pages had no code, without a
/// word in the converter or in `culprits`, and the guard came, stood next
/// to Talan and nothing happened: 64 pages of ABL on 8 maps, 284 more in
/// three of the other games. See `collide_with_hero` in
/// runtime/event_routes.s and, for the event on **another** layer that shares
/// the hero's cell, `collision_here` in runtime/action_key.s.
fn triggerable(trigger: i32) -> bool {
    matches!(
        trigger,
        TRIGGER_ACTION
            | TRIGGER_TOUCH_HERO
            | TRIGGER_COLLISION
            | TRIGGER_AUTOSTART
            | TRIGGER_PARALLEL
    )
}

/// The animation types that fix the direction, plus `spin`: an event with
/// one does not turn toward the hero.
///
/// An event with a graphic **turns toward the hero** when he triggers it,
/// unless it has a fixed direction: it is the
/// `SetFacing(GetDirectionToCharacter(GetPlayer()))` of
/// `Game_Event::ScheduleForegroundExecution`. Since 2026-09-11 it is done,
/// on both sides —before, it answered facing wherever it was—. The rules, which the ROM
/// follows in `turn_fire` and company:
///
/// * It turns if its page turns —a CharSet, since a chipset tile has nowhere
///   to look, and an animation that does not fix the direction: this— and it
///   has no route: with a route, the route decides where it looks. The ones
///   that walk on their own always have a route, so they do not turn; in
///   RM2k they pause while their page runs and they do, and that is not
///   modeled.
/// * It looks toward the hero while **that event's page** lasts, and at the
///   end it goes back to its pose: `OnFinishForegroundEvent`'s
///   `UpdateFacing`.
/// * A refresh that changes its page undoes it if the new one fixes the
///   direction or draws something else; with the same graphic it stays
///   turned, whether or not the hero could turn it on that page, as in
///   `RefreshPage`. If the new one brings another CharSet with the same
///   direction and column, RM2k leaves it turned with the new drawing and
///   here it is undone: declared.
/// * A route that grabs it undoes it, and so does loading a map.
///
/// On the console a still one shares its VRAM slot with the other still
/// ones of the same pose, so to turn it moves to **the map's turn slot** —a
/// single one, because one turns at a time— and there the pose is uploaded
/// from the twelve of its graphic, which is why they go into the cartridge.
/// The one that walks or animates while still turns in its own slot.
///
/// The animation types with a fixed direction are the `fixed_*` of
/// `rpg::EventPage::AnimType`, plus `spin`, which turns on its own and does
/// not obey either.
///
/// **A page without commands does not turn**: `ScheduleForegroundExecution`
/// returns on an empty list before `SetFacing`. Until 2026-10-16 it did
/// here, and a still event that turns animates in a slot of its own: the
/// sixty-one empty torches of A Blurred Line's map 148 wanted sixty-one
/// slots instead of their twins' two, and stood still.
fn turns(page: &Page) -> bool {
    !page.commands.is_empty()
        && !page.character_name.is_empty()
        && !matches!(
            page.animation_type,
            ANIM_FIXED_NOT_CONTINUOUS | ANIM_FIXED_CONTINUOUS | ANIM_FIXED_GRAPHIC | ANIM_SPIN
        )
}

/// The pages the ROM needs to resolve the map's events, one record each.
///
/// **All** the pages of an event go, not only the ones that trigger: which
/// one stays active depends on the conditions of all of them, and a later
/// page that triggers nothing still wins and keeps the one below from
/// running. An event with a condition the ROM cannot evaluate —a timer next
/// to a variable— is left out whole: running the wrong page is worse than
/// running none.
///
/// And **all** events go, whether or not they have a page that triggers
/// something: since 2026-09-05 the table also says which layer the active
/// page is on, which is what decides whether the event blocks the hero's
/// way —or another event's—, and any event does that, even one that runs
/// nothing. Before, only the ones with code were stored, and a droid without
/// a compilable page —the battle one— would not have stopped anyone.
///
/// If some page of the event asks for a condition the ROM does not know how
/// to evaluate then it is not known which page is active, and running the
/// wrong one is worse than running none. The whole event is left out, and
/// it does not block either: its layer is as unknown as its code.
///
/// What each page draws is not here: it is the caller's, who knows the
/// ChipSet and what it drew.
pub fn map_pages(ctx: &mut Ctx, map: &Map, map_events: &MapEvents) -> Result<Vec<answer::Page>> {
    let mut out = Vec::new();
    let place = |event: &crate::game::Event, page: Option<i32>| Origin::Page {
        map: map.id,
        event: event.id,
        page,
        x: event.x,
        y: event.y,
    };
    // An event left out whole: none of its pages runs, blocks or is drawn.
    let left_out = |ctx: &mut Ctx, event: &crate::game::Event, why: String| {
        ctx.losses.enter(place(event, None));
        ctx.losses.lose(None, crate::losses::EVENT_LEFT_OUT, why);
        ctx.losses.leave();
    };
    // Which events are left out whole, first: the page table skips them, so
    // every page's index in it —what a call to it carries— is known only
    // once they are.
    let mut skipped: HashSet<i32> = HashSet::new();
    for event in &map.events {
        if let Some((why, _)) = left_out_why(ctx.indices, event) {
            left_out(ctx, event, format!("the event is left out: {why}"));
            skipped.insert(event.id);
        }
    }
    let map_events = map_events.without(map, &skipped);
    let faceless = faceless_pages(ctx.game, map);
    let out_of_step = route::out_of_step(map);
    // Which pages compiled, for the chains of calls below.
    let mut compiled: HashSet<(i32, i32)> = HashSet::new();
    for (number, event) in map.events.iter().enumerate() {
        if skipped.contains(&event.id) {
            continue;
        }
        let families = route::families(&event.pages);
        for (page_number, page) in event.pages.iter().enumerate() {
            ctx.losses.enter(place(event, Some(page.id)));
            page_losses(ctx, page);
            let c = &page.condition;
            let mut code = None;
            // **An automatic or parallel page without a single command starts
            // nothing.** It is `Game_Interpreter::Push`, which returns right
            // away with an empty list: the interpreter does not keep running
            // and the player walks. Here, instead, the empty page became the
            // active one, ran in one tick, ended, and since an automatic page
            // repeats while it stays active, it started again: the map stayed
            // frozen forever and the hero did not take a step.
            //
            // It is the idiom with which RM2k deactivates an event —a page
            // below turns on the switch that activates one above, and that one
            // is empty—, so it is not a rare case: in Rat Tracks B1 there are
            // two, and the map was unplayable.
            //
            // It is turned off by leaving its code out, which is what the
            // converter already looks at to decide whether an automatic page
            // counts: the page's bit 7.
            //
            // Nor does the event's touch, which fires on every frame while
            // the hero shares the cell and holds him there: measured in
            // RPG_RT 2000, where he walks over a page with no command and
            // does not get off one with a comment. The Frozen World's beaten
            // monsters are that page, below him.
            let empty = page.commands.is_empty()
                && matches!(
                    page.trigger,
                    TRIGGER_AUTOSTART | TRIGGER_PARALLEL | TRIGGER_COLLISION
                );
            if triggerable(page.trigger) && !empty {
                // A parallel page pastes what it calls: the ROM has one call
                // stack, the foreground's. See `shared` in `Ctx` and
                // `MapEvents::stack`.
                let shared = ctx.shared;
                let mut me = map_events
                    .for_event(event.id)
                    .starting_faceless(faceless.contains(&(event.id, page_number as i32 + 1)));
                if page.trigger == TRIGGER_PARALLEL {
                    ctx.shared = None;
                    me = me.pasting();
                }
                let key = std::mem::replace(&mut ctx.decision_key, decision_key(page.trigger));
                let out = compile_page(ctx, &page.commands, Some(me), 0, 0);
                ctx.shared = shared;
                ctx.decision_key = key;
                code = out?;
                // **And the same with one that compiles to nothing**: all it
                // had were calls that got skipped —see `compile_call`—. In
                // RM2k it is not empty, and what it calls is what turns it
                // off; here it would be the empty page above, with the map
                // frozen. It is `AfterBattleMint` on the maps with
                // encounters: with switch 498, which turns on each troop's
                // turn 0 page, it calls common event 35, `ResetAfterBattles`,
                // which does not compile and is the one that turns 498 off.
                // Without this, the first battle on those maps left the hero
                // unable to take a step.
                if code.as_deref() == Some(&[OP_DONE][..])
                    && matches!(page.trigger, TRIGGER_AUTOSTART | TRIGGER_PARALLEL)
                {
                    code = None;
                }
            }
            if code.is_some() {
                compiled.insert((event.id, page_number as i32 + 1));
            }
            // **The timer travels in the variable's place**, with a slot no
            // variable has: the page record has no room for another condition
            // and the BSS none for a copy of it. It is
            // `Game_Event::AreConditionsMet`: the page holds while the seconds
            // left are at most `timer_sec`. Only one event of the game asks
            // for it —the 81 of map 312, the fire's Game Over— and no page
            // asks for both; one that did is left out above.
            let variable = match (c.variable, c.timer) {
                (Some((v, comparison, value)), _) => {
                    let slot = variable_slot(ctx.indices, v)?;
                    Some((slot.into(), comparison.into(), value.into()))
                }
                (None, Some(seconds)) => Some((TIMER_SLOT.into(), AT_MOST.into(), seconds.into())),
                (None, None) => None,
            };
            let indices = ctx.indices;
            // Its graphics are not even numbered, if it is not walked: they
            // would take room in the map's bank.
            let still = out_of_step.contains(&(event.id, page.id));
            let operand = |command: i32, extras: &[Extra]| {
                if command == ROUTE_SOUND {
                    own_sound(ctx, extras)
                } else {
                    own_graphic(ctx, extras)
                }
            };
            let own_route = if still {
                None
            } else {
                route::own(page, indices, operand)
            };
            own_route_losses(ctx, page, own_route.is_some(), still);
            let own_route = own_route.map(|own| answer::OwnRoute {
                family: families[page_number],
                ..own
            });
            out.push(answer::Page {
                event: number,
                page: page_number,
                trigger: page.trigger,
                switch_a: c.switch_a.unwrap_or(0),
                switch_b: c.switch_b.unwrap_or(0),
                actor: c.actor.unwrap_or(0),
                variable,
                item: c.item.unwrap_or(0),
                layer: page.layer,
                frequency: page.move_frequency,
                speed: page.move_speed,
                route_targets: code.as_deref().map(route_targets).unwrap_or_default(),
                route_graphics: code.as_deref().map(route_graphics).unwrap_or_default(),
                route_turns: code.as_deref().map(route_turns).unwrap_or_default(),
                route_poses: code.as_deref().map(route_poses).unwrap_or_default(),
                code: code.map(answer::Hex),
                own_route,
                turns: turns(page),
                pure: page.trigger == TRIGGER_PARALLEL && crate::commons::pure_page(&page.commands),
            });
            ctx.losses.leave();
        }
    }
    // The calls to a page that has no code: the console skips them —the
    // table's pointer is zero—, which is what a call to a body that does
    // not compile has always done; said here, where the call is.
    for call in map_events.page_calls.borrow().iter() {
        if compiled.contains(&(call.event, call.page)) {
            continue;
        }
        ctx.losses.lose_on(
            call.path.clone(),
            Some(CALL_EVENT),
            "call-skipped",
            format!(
                "event {}'s page {} does not compile here, and the call is skipped",
                call.event, call.page
            ),
        );
    }
    // And the chains of calls deeper than the console's stack: a call past
    // it is skipped, and nothing in the console says so. Counted from each
    // page that runs in the foreground, through the pages it calls and the
    // shared common events, as a bound: a page that may call is counted
    // whether it ends up calling or pasting.
    for event in &map.events {
        for (k, page) in event.pages.iter().enumerate() {
            let number = k as i32 + 1;
            if page.trigger == TRIGGER_PARALLEL || !compiled.contains(&(event.id, number)) {
                continue;
            }
            let depth = call_depth(ctx, &map_events, &compiled, Node::Page(event.id, number));
            let text = match depth {
                // The root is a frame too, and not on the stack: a chain of
                // `d` frames pushes `d - 1`.
                Some(d) if d <= CALL_LEVELS + 1 => continue,
                Some(d) => format!(
                    "a chain of {} calls starts here, and the console's stack holds {CALL_LEVELS}: the ones past it are skipped",
                    d - 1
                ),
                None => format!(
                    "the calls from here loop, and the console's stack holds {CALL_LEVELS}: the ones past it are skipped"
                ),
            };
            ctx.losses.enter(place(event, Some(page.id)));
            ctx.losses
                .lose(Some(CALL_EVENT), "call-stack-exceeded", text);
            ctx.losses.leave();
        }
    }
    Ok(out)
}

/// The events of `map` left out whole that the converter's log warns
/// about, and why: what [`answer::CompiledMap`]'s `left_out` carries. In
/// the answer and not printed here, so an answer from the cache says it
/// too, and once: the pages are walked more than once per conversion.
pub fn warned_left_out(indices: &Indices, map: &Map) -> Vec<(i32, String)> {
    map.events
        .iter()
        .filter_map(|event| match left_out_why(indices, event) {
            Some((why, true)) => Some((event.id, why)),
            _ => None,
        })
        .collect()
}

/// Why an event is left out whole, if it is, and whether the converter's
/// log warns about it: a condition the ROM cannot evaluate, or one it would
/// read outside its tables. The whole event and not the page, because the
/// table is indexed by the event's pages, and dropping one would shift the
/// others.
fn left_out_why(indices: &Indices, event: &crate::game::Event) -> Option<(String, bool)> {
    if event
        .pages
        .iter()
        .any(|p| p.condition.timer.is_some() && p.condition.variable.is_some())
    {
        return Some((
            "a page's condition asks for the timer and a variable".into(),
            false,
        ));
    }
    // A page whose condition names a variable that has no slot (the game
    // has more than the bytecode's slot holds: see `VAR_SLOT_MAX`).
    if let Some(v) = event
        .pages
        .iter()
        .filter_map(|p| p.condition.variable)
        .map(|(v, _, _)| v)
        .find(|&v| variable_slot(indices, v).is_err())
    {
        return Some((
            format!("a page's condition names variable {v}, which has no slot"),
            true,
        ));
    }
    // And the same with a switch past the ROM's table, which the console
    // would test in whatever RAM follows it: until 2026-10-15 the table
    // was 1024 switches for every game, and Vampires Dawn's map 433 picked
    // its figures' dead page that way. The table holds every switch the
    // game names —see `indices::switch_top`—, so this guards a mistake.
    if let Some(s) = event
        .pages
        .iter()
        .flat_map(|p| [p.condition.switch_a, p.condition.switch_b])
        .flatten()
        .find(|&s| !indices.holds_switch(s as i64))
    {
        return Some((
            format!("a page's condition names switch {s}, past the ROM's table"),
            true,
        ));
    }
    None
}

/// A frame in a chain of calls: a page of the map, or a shared common
/// event's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Node {
    Page(i32, i32),
    Common(i32),
}

/// How many frames a chain of calls from `root` can be waiting at once,
/// counting `root` as the first: `OP_CALL_PAGE` to the pages of the map
/// that compiled, and `OP_CALL` to the shared common events the cartridge
/// has, through both. None if the calls loop. A pasted call counts as a
/// frame too: it is a bound, and the console's stack is what it is measured
/// against.
fn call_depth(
    ctx: &Ctx,
    me: &MapEvents,
    compiled: &HashSet<(i32, i32)>,
    root: Node,
) -> Option<usize> {
    fn walk(
        ctx: &Ctx,
        me: &MapEvents,
        compiled: &HashSet<(i32, i32)>,
        node: Node,
        open: &mut Vec<Node>,
        memo: &mut HashMap<Node, usize>,
    ) -> Option<usize> {
        if let Some(&d) = memo.get(&node) {
            return Some(d);
        }
        if open.contains(&node) {
            return None;
        }
        open.push(node);
        let empty = Vec::new();
        let commands: &[Command] = match node {
            Node::Page(e, p) => me
                .pages(e)
                .and_then(|pages| pages.get((p - 1) as usize))
                .unwrap_or(&empty),
            Node::Common(n) => ctx
                .game
                .common_events
                .get(&n)
                .map_or(&empty[..], |c| &c.commands),
        };
        let mut deepest = 0;
        for c in commands
            .iter()
            .filter(|c| c.code == CALL_EVENT && c.parameters.len() >= 2)
        {
            let p = &c.parameters;
            let callee = match (p[0], node) {
                (0, _) if ctx.shared.is_some_and(|s| s.contains_key(&p[1])) => Node::Common(p[1]),
                (1, Node::Page(..)) if p.len() >= 3 && compiled.contains(&(p[1], p[2])) => {
                    Node::Page(p[1], p[2])
                }
                // By a variable it can be any page of the map: one frame,
                // the least it takes.
                (2, _) => {
                    deepest = deepest.max(1);
                    continue;
                }
                _ => continue,
            };
            deepest = deepest.max(walk(ctx, me, compiled, callee, open, memo)?);
        }
        open.pop();
        memo.insert(node, deepest + 1);
        Some(deepest + 1)
    }
    walk(
        ctx,
        me,
        compiled,
        root,
        &mut Vec::new(),
        &mut HashMap::new(),
    )
}

/// What a map's page loses whatever its commands: the fields nothing
/// compiles.
fn page_losses(ctx: &mut Ctx, page: &Page) {
    let mut lose = |kind, text: &str| ctx.losses.lose(None, kind, text);
    if page.translucent && !page.character_name.is_empty() {
        lose(
            "translucent-drawn-opaque",
            "the event is drawn opaque instead of half transparent",
        );
    }
    if page.overlap_forbidden && page.move_type != MOVE_STATIONARY {
        lose(
            "overlap-not-forbidden",
            "\"forbid overlap\" is not kept: it collides only with events on its layer",
        );
    }
}

/// What a page's own route loses, walked without some commands or not at
/// all: see `route::own`.
fn own_route_losses(ctx: &mut Ctx, page: &Page, walked: bool, out_of_step: bool) {
    let mut lose = |kind, text: &str| ctx.losses.lose(None, kind, text);
    let walks = (MOVE_RANDOM..=MOVE_AWAY).contains(&page.move_type)
        || (page.move_type == MOVE_CUSTOM && !page.route.is_empty());
    if !walks {
        return;
    }
    if out_of_step {
        lose(
            "own-route-out-of-step",
            "the page's own route is not walked, nor the others that go in step with it: they are more on a screen than the console walks at once",
        );
        return;
    }
    if !walked {
        lose(
            "own-route-not-walked",
            "the page's own route is not walked: the event stands still",
        );
        return;
    }
    if page.move_type != MOVE_CUSTOM {
        return;
    }
    if page.route.contains(&ROUTE_SOUND) && !route::sounds_fit(&page.route) {
        lose(
            "sound-not-played",
            "the sounds in the page's own route do not play: with them it is too long",
        );
    }
    if page.route.iter().any(|c| ROUTE_TRANSPARENCY.contains(c)) {
        lose(
            "route-transparency-all-or-nothing",
            "the own route's steps of transparency show the character or hide it, with nothing in between",
        );
    }
}

/// The index in the map's table of the graphic a page's own route asks for,
/// or `None`, noted, if the table has no room for it.
fn own_graphic(ctx: &mut Ctx, extras: &[Extra]) -> Option<usize> {
    let [name, index] = extras else { return None };
    let (name, index) = (name.text(), index.int() as i32);
    let graphics = ctx.graphics.as_deref_mut()?;
    let Some(k) = graphics.index_capped(name, index) else {
        ctx.losses.lose(
            None,
            "route-graphic-not-changed",
            format!("the own route's change to {name}[{index}] is dropped: the map's table of route graphics is full"),
        );
        return None;
    };
    graphics.on_events.insert((name.to_string(), index));
    Some(k)
}

/// The index of the effect a page's own route plays, as a `MoveEvent`'s in
/// `compile_route`, or `None` for one that does not sound.
fn own_sound(ctx: &mut Ctx, extras: &[Extra]) -> Option<usize> {
    let [name, volume, tempo, balance] = extras else {
        return None;
    };
    if route::silent(extras) {
        return None;
    }
    if ctx.songs.is_none() {
        ctx.losses.lose(
            None,
            "sound-not-played",
            format!(
                "the own route's {:?} does not sound: no song registry here",
                name.text()
            ),
        );
        return None;
    }
    let [volume, tempo, balance] = [volume, tempo, balance].map(|e| e.int() as i32);
    let sound = (name.text().to_string(), volume, tempo, balance);
    Some(sound_index(ctx, None, sound, true))
}

/// Where the routes a compiled page gives the map's events are in its code.
/// Not the hero's, who is not an event, nor one without commands: that one
/// stops whoever walks and sends nobody anywhere, so an event that only
/// gets those can still be drawn into the background.
fn event_routes(code: &[u8]) -> impl Iterator<Item = usize> + '_ {
    instructions(code).filter(|&at| code[at] == OP_ROUTE && code[at + 1] != 0 && code[at + 3] != 0)
}

/// The events a compiled page sends a route to, by index in the map's
/// table, sorted. The bytecode is walked and not the commands, which is what
/// makes it the truth and not a guess: what counts is what ended up emitted.
/// Target 0 is the hero, who is not an event.
fn route_targets(code: &[u8]) -> Vec<usize> {
    let mut targets: Vec<usize> = event_routes(code)
        .map(|at| code[at + 1] as usize - 1)
        .collect();
    targets.sort();
    targets.dedup();
    targets
}

/// The graphics a compiled page's routes give the map's events, as
/// `[event index, graphic index]` —the index in the map's `graphics`, what
/// command 34 carries—, sorted and without repeats. The hero is not an
/// event and does not count. Wally reads it to give a row to an event whose
/// pages draw nothing and that a route dresses: without one, the ROM's
/// `change_graphic` has nowhere to put the graphic.
fn route_graphics(code: &[u8]) -> Vec<[usize; 2]> {
    let mut out: Vec<[usize; 2]> = Vec::new();
    for at in event_routes(code) {
        let target = code[at + 1] as usize - 1;
        let path = &code[at + 4..at + 4 + code[at + 3] as usize];
        for (command, operands) in route::path_commands(path) {
            if let (ROUTE_CHANGE_GRAPHIC, Some(&g)) = (command, operands.first()) {
                out.push([target, g as usize]);
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The events every route of a compiled page only turns, by index, sorted:
/// a subset of [`route_targets`]. A route to one of them that does
/// anything else —a step, a jump, a graphic, the animation— leaves it out.
/// Wally reads it to keep a still event that a route only turns still in
/// a map with a cache of slots, where its twins share its poses: Zounds'
/// map 96, fifty-six floor switches that each turn themselves when pressed.
fn route_turns(code: &[u8]) -> Vec<usize> {
    let mut turned = BTreeSet::new();
    let mut other = BTreeSet::new();
    for at in event_routes(code) {
        let target = code[at + 1] as usize - 1;
        let path = &code[at + 4..at + 4 + code[at + 3] as usize];
        let only_turns = route::path_commands(path).all(|(command, _)| route::in_place(command));
        if only_turns {
            turned.insert(target);
        } else {
            other.insert(target);
        }
    }
    turned.difference(&other).copied().collect()
}

/// What the routes a compiled page sends each event can make it show, as
/// `(event index, [`route::poses`])`, sorted. Wally reads it to choose a
/// character's colours from the poses some route or page can show.
fn route_poses(code: &[u8]) -> Vec<(usize, u16)> {
    let mut out: BTreeMap<usize, u16> = BTreeMap::new();
    for at in event_routes(code) {
        let target = code[at + 1] as usize - 1;
        let path = &code[at + 4..at + 4 + code[at + 3] as usize];
        let commands = route::path_commands(path).map(|(command, _)| command);
        *out.entry(target).or_default() |= route::poses(commands);
    }
    out.into_iter().collect()
}

/// A page condition's variable has a slot always: the sweep saw it. And
/// not the one the record reserves, [`TIMER_SLOT`], the timer: the slots
/// stop at RM2k's five thousand variables, so this is a wall for no game.
fn variable_slot(indices: &Indices, v: i32) -> Result<u16> {
    let slot = indices
        .variable_slot(v as i64)
        .map_err(|_| Bad::new(format!("variable {v} of a page condition has no slot")))?;
    if slot >= TIMER_SLOT {
        return Err(Bad::new(format!(
            "variable {v} of a page condition takes slot {slot}, which the page record reserves"
        )));
    }
    Ok(slot)
}

/// The slot a page record's variable condition carries to mean "the
/// timer's seconds": `conditions_ok` reads `timer_sec` instead. The
/// highest the record's thirteen bits hold: see `PAGE_VAR_SLOT` in
/// rm2k-snes-mapdata's engine.
pub const TIMER_SLOT: u16 = 0x1FFF;

/// `compare_var`'s `<=`: the codes are `CheckOperator`'s, `==` `>=` `<=` `>`
/// `<` `!=`.
const AT_MOST: i32 = 2;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The pages of every map, by map, as `(event index, page index)` and
/// whether they compile: the question the party's scan asks.
pub type Compiles = BTreeMap<i32, Vec<(usize, usize, bool)>>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Condition;

    fn page(commands: Vec<Command>) -> Page {
        Page {
            trigger: 0,
            layer: 1,
            move_type: 0,
            move_frequency: 3,
            move_speed: 6,
            animation_type: 1,
            character_name: "Crown7".into(),
            character_index: 3,
            character_pattern: 1,
            commands,
            route: Vec::new(),
            route_operands: Vec::new(),
            route_repeat: true,
            route_skippable: false,
            condition: Condition::default(),
            id: 1,
            translucent: false,
            overlap_forbidden: false,
        }
    }

    /// Which pages start with no face: talking, touching and autostart, not
    /// a parallel one nor one a page calls; and none when a call's target
    /// cannot be told.
    #[test]
    fn the_pages_the_player_starts_and_nothing_calls_start_faceless() {
        let with = |trigger: i32, commands: Vec<Command>| Page {
            trigger,
            ..page(commands)
        };
        let call = |event: i32, page: i32| Command::new(CALL_EVENT, 0, "", vec![1, event, page]);
        let event = |id: i32, pages: Vec<Page>| crate::game::Event {
            id,
            x: 0,
            y: 0,
            pages,
            starting: None,
        };
        let mut map = Map {
            id: 5,
            events: vec![
                event(
                    1,
                    vec![
                        with(TRIGGER_ACTION, vec![call(2, 1)]),
                        with(TRIGGER_AUTOSTART, vec![]),
                    ],
                ),
                event(
                    2,
                    vec![
                        with(TRIGGER_ACTION, vec![]),
                        with(TRIGGER_COLLISION, vec![]),
                    ],
                ),
                event(
                    3,
                    vec![
                        with(TRIGGER_PARALLEL, vec![]),
                        with(TRIGGER_TOUCH_HERO, vec![]),
                    ],
                ),
            ],
        };
        let mut game = crate::game::Game::default();
        let faceless: BTreeSet<(i32, i32)> = faceless_pages(&game, &map).into_iter().collect();
        assert_eq!(faceless, BTreeSet::from([(1, 1), (1, 2), (2, 2), (3, 2)]));
        // "This event" from a page is that page's event.
        map.events[2].pages[1].commands = vec![call(10005, 2)];
        assert!(!faceless_pages(&game, &map).contains(&(3, 2)));
        // A call by variables could be to any page.
        game.common_events.insert(
            4,
            crate::game::CommonEvent {
                trigger: 5,
                switch_flag: false,
                switch_id: 1,
                commands: vec![Command::new(CALL_EVENT, 0, "", vec![2, 1, 2])],
            },
        );
        assert!(faceless_pages(&game, &map).is_empty());
    }

    #[test]
    fn a_page_without_commands_does_not_turn() {
        // A Blurred Line's map 148: sixty-one torches on the hero's layer,
        // action pages with nothing in them. RM2k never turns them, and
        // here turning kept each one out of its twins' slot.
        assert!(!turns(&page(Vec::new())));
        assert!(turns(&page(vec![Command::new(
            10110,
            0,
            "hot",
            Vec::new()
        )])));
    }

    #[test]
    fn a_route_graphic_is_not_a_switch_s_number() {
        // Switch 34 on, then graphic 1: the switch's low byte is not a
        // command 34.
        let code = [OP_ROUTE, 1, 8, 5, 32, 34, 0, 34, 1, OP_DONE];
        assert_eq!(route_graphics(&code), vec![[0, 1]]);
    }

    #[test]
    fn a_route_graphic_is_its_event_and_index() {
        // Event index 1 gets graphic 3 after a sound whose low byte is a 34,
        // which is not a command; the hero's graphic 5 does not count; and
        // event index 0 gets graphic 0 twice and 2 once.
        let code = [
            OP_ROUTE, 2, 8, 6, 35, 34, 0, 34, 3, 1, //
            OP_ROUTE, 0, 8, 2, 34, 5, //
            OP_ROUTE, 1, 8, 6, 34, 0, 2, 34, 2, 0, //
            OP_ROUTE, 1, 8, 2, 34, 0, //
            OP_DONE,
        ];
        assert_eq!(route_graphics(&code), vec![[0, 0], [0, 2], [1, 3]]);
    }

    #[test]
    fn a_route_that_only_turns_is_told_apart() {
        // Event index 0 faces left after a sound whose low byte is a step
        // up; index 1 faces left and also steps down in another route of
        // the page; index 2 gets a graphic; the hero does not count.
        let code = [
            OP_ROUTE, 1, 8, 4, 35, 0, 0, 15, //
            OP_ROUTE, 2, 8, 2, 15, 23, //
            OP_ROUTE, 2, 8, 1, 2, //
            OP_ROUTE, 3, 8, 2, 34, 0, //
            OP_ROUTE, 0, 8, 1, 15, //
            OP_DONE,
        ];
        assert_eq!(route_turns(&code), vec![0]);
    }

    #[test]
    fn a_route_that_fades_an_event_does_not_only_turn_it() {
        // ABL's map 2 screens: five 40s and nothing else. An event that
        // fades is not one Wally may draw into the background —it would
        // stay there at any transparency—, and `route_turns` is what tells
        // it so: a 40 or a 41 is not turning in place.
        let code = [
            OP_ROUTE, 1, 8, 5, 40, 40, 40, 40, 40, //
            OP_ROUTE, 2, 8, 2, 15, 41, //
            OP_DONE,
        ];
        assert_eq!(route_turns(&code), Vec::<usize>::new());
        assert_eq!(route_targets(&code), vec![0, 1]);
    }

    #[test]
    fn a_route_without_commands_sends_nobody() {
        let code = [
            OP_ROUTE, 1, 8, 0, //
            OP_ROUTE, 2, 8, 1, 2, //
            OP_DONE,
        ];
        assert_eq!(route_targets(&code), vec![1]);
        assert_eq!(route_turns(&code), Vec::<usize>::new());
    }
}
