//! The route graphics that are numbered somewhere else than in the table of
//! the map whose page gives them.
//!
//! **After a jump to another map.** A foreground page that `Teleport`s keeps
//! running on the other side —see [`MapEvents::after_jump`]—, and a route's
//! command 34 there runs on the destination's table of graphics, which the
//! console loaded with its map: the index it carries has to be the
//! destination's. Until 2026-10-19 the compiler numbered it in the table of
//! the map the page is on, and The Frozen World's battle showed it: the
//! command grid, map 3, jumps to the battle, map 1, and gives the hero the
//! plate picked, `Plates1 6`, index 1 of map 3's table; index 1 of map 1's
//! is Borto. So before compiling any map, every page of the cartridge is
//! walked as the compiler will walk it, and each graphic it gives after a
//! jump is noted for the destination. A common event's body is walked too,
//! as the shared body the cartridge compiles —a call from a page is an
//! `OP_CALL` to it, not its commands pasted—: a body that jumps runs there.
//! They are the battle's turns in The Frozen World, common events 3, 4 and
//! 8, which jump to the command grid and give the hero the graphic of
//! whoever picks next.
//!
//! **In a common event's body, before any jump.** The body is compiled once
//! and runs on whatever map calls it, so its graphic is numbered at the
//! same index in the table of **every** map that may run it: the bodies'
//! graphics go right after the associations, in the maps whose pages call
//! one of those bodies —or all of them, if an automatic common event or a
//! test page reaches one—. It is the associations' way, see [`Graphics`].
//! The Frozen World's item screen, map 14, calls common event 18 to give the
//! hero the graphic of whoever uses the item.
//!
//! Each map's table starts so: the associations, the bodies' graphics if
//! the map carries them, and the graphics the pages give after jumping
//! there. Their indices are known before any page is compiled, and the
//! sprite bank of the map gets them like any other of its graphics: the
//! converter asks Wally for the table.
//!
//! **In a route the jump catches.** The hero's route outlives the map: what
//! is left of it is walked on the other side —`code_carry_before` in the
//! runtime—, and a `MoveEvent` with a `Teleport` right behind has walked
//! nothing yet. RM2k gives him the graphic there, over the leader's. ABL's
//! map 12 hides him so before its jump to map 14, and until 2026-12-24 the
//! index, map 12's, was read in map 14's table: a Lazer Teeth stood where
//! nobody should. The route is written once and read on either map, so its
//! graphic has the same index in both: the tables of the maps on the two
//! sides of such a jump carry the bodies' graphics and the caught ones, all
//! of them, in the same order, with [`nobody`] in the place of each one
//! that map does not show, which costs its entry and no pose. What is
//! caught is what the commands between leave unsure: see
//! [`Landings::catch`].
//!
//! What is left loses the change with a warning instead of drawing another
//! graphic: a jump whose destination is not a constant —a
//! `RecallToLocation`—. A **parallel** page or common event is not walked:
//! it does not keep running there, it goes on in the same frame on its own
//! map —see `op_teleport` in the runtime—, and its graphics are its own
//! map's, or dropped in a parallel common event, as before: but for the
//! associations, at the same index in every map's table.
//!
//! [`MapEvents::after_jump`]: crate::pages::MapEvents::after_jump

use crate::answer::Landed;
use crate::codes::{
    CALL_EVENT, MEMORIZE_LOCATION, MOVE_EVENT, PROCEED_WITH_MOVEMENT, RECALL_TO_LOCATION,
    ROUTE_CHANGE_GRAPHIC, SHOW_MESSAGE, TELEPORT, TRIGGER_PARALLEL, WAIT,
};
use crate::compile::{note_constant, CALL_MAX, ROUTE_HERO};
use crate::game::{Command, CommonEvent, Map};
use crate::registry::Graphics;
use crate::route;
use rm2k_rules::whereabouts::{Line, Place as Where, Whereabouts};
use std::collections::{BTreeMap, BTreeSet, HashMap};

type Pair = (String, i32);

/// The graphic of an entry that only keeps the next ones in their place: a
/// CharSet with no name, which draws nothing.
fn nobody() -> Pair {
    (String::new(), 0)
}

/// A route of the hero's that a jump may find with graphics still to give:
/// see [`Landings::catch`].
struct Unfinished {
    graphics: Vec<Pair>,
    /// Whether it does something that takes time before the last of them.
    slow: bool,
    /// The shallowest indentation since: a command deeper than that may not
    /// have run after it.
    indent: i32,
}

/// Where the commands being walked run.
#[derive(Clone, Copy)]
enum Place<'m> {
    /// A map's page.
    Page(&'m Map),
    /// A common event's body, by number.
    Body(i32),
}

/// Each map's table of route graphics as it starts: see the module.
#[derive(Debug, Clone, Default)]
pub struct Landings {
    associations: Vec<Pair>,
    /// The graphics the common events' bodies give before any jump, in the
    /// order of their numbers.
    bodies: Vec<Pair>,
    /// The maps that carry `bodies`, and whether all of them do.
    carriers: BTreeSet<i32>,
    everywhere: bool,
    /// What the pages give after jumping to each map.
    landed: BTreeMap<i32, Vec<Pair>>,
    /// Those of them a route gives an event and not the hero: see
    /// [`Graphics::on_events`].
    on_events: BTreeMap<i32, BTreeSet<Pair>>,
    /// By map and event id, what the routes given there after a jump do to
    /// the event: see [`Landings::routes`].
    routes: BTreeMap<i32, BTreeMap<i32, Sent>>,
    /// The graphics of the hero's routes a jump catches, in the order they
    /// are found, and the maps on either side of one of those jumps.
    caught: Vec<Pair>,
    sides: BTreeSet<i32>,
    /// By map, the ones its own pages give before such a jump. The ones for
    /// the other side are in `landed`.
    given: BTreeMap<i32, BTreeSet<Pair>>,
}

/// What the routes given to an event after a jump do to it.
#[derive(Debug, Clone, Default)]
struct Sent {
    /// What they can make it show: see [`route::poses`].
    poses: u16,
    /// Whether one does more than turning it: see [`route::in_place`].
    moved: bool,
    graphics: BTreeSet<Pair>,
}

/// What a walk gathers besides the graphics: which common events run where.
#[derive(Default)]
struct Calls {
    /// By map: the common events called there —from its pages, or after a
    /// jump to it—.
    on_map: BTreeMap<i32, BTreeSet<i32>>,
    /// By common event: the ones its body calls before jumping.
    by_body: BTreeMap<i32, BTreeSet<i32>>,
    /// The common events already walked as pasted after a jump, with the
    /// map they were pasted on.
    pasted: BTreeSet<(i32, i32)>,
    /// The graphics each body gives before jumping.
    graphics: BTreeMap<i32, Vec<Pair>>,
}

impl Landings {
    /// Walks the pages of `maps` —the cartridge's— and the `commons`;
    /// `in_cartridge` says whether a map id is one of them, which is when a
    /// `Teleport` keeps the page running there and not as a message (see
    /// `TELEPORT` in compile.rs). `everywhere` are the common events that
    /// run on any map: the automatic ones and the ones the test pages call.
    pub fn gather(
        maps: &[Map],
        commons: &BTreeMap<i32, CommonEvent>,
        associations: &[Pair],
        everywhere: &BTreeSet<i32>,
        in_cartridge: impl Fn(i64) -> bool,
    ) -> Landings {
        let mut landings = Landings {
            associations: associations.to_vec(),
            ..Default::default()
        };
        let mut calls = Calls::default();
        let by_id: BTreeMap<i32, &Map> = maps.iter().map(|m| (m.id, m)).collect();
        for map in maps {
            for event in &map.events {
                for page in &event.pages {
                    if page.trigger != TRIGGER_PARALLEL {
                        landings.walk(
                            Place::Page(map),
                            &page.commands,
                            None,
                            &in_cartridge,
                            &by_id,
                            commons,
                            &mut calls,
                            0,
                        );
                    } else {
                        // It goes on on its own map, but the hero's route is
                        // caught all the same.
                        let places = vec![Some(map.id); page.commands.len()];
                        let recalled = recalled_maps(&page.commands, |_| Some(map.id));
                        landings.catch(&page.commands, &places, &recalled, true, &in_cartridge);
                    }
                }
            }
        }
        for (&n, common) in commons {
            if common.trigger != TRIGGER_PARALLEL {
                landings.walk(
                    Place::Body(n),
                    &common.commands,
                    None,
                    &in_cartridge,
                    &by_id,
                    commons,
                    &mut calls,
                    0,
                );
            }
        }
        for graphics in calls.graphics.values() {
            for g in graphics {
                if !landings.associations.contains(g) && !landings.bodies.contains(g) {
                    landings.bodies.push(g.clone());
                }
            }
        }
        // Who may run a body that gives a graphic: through the calls of the
        // bodies, down to the ones that give one.
        let giving: BTreeSet<i32> = calls.graphics.keys().copied().collect();
        let reaches = |starts: &BTreeSet<i32>| {
            let mut seen = BTreeSet::new();
            let mut pending: Vec<i32> = starts.iter().copied().collect();
            while let Some(n) = pending.pop() {
                if seen.insert(n) {
                    pending.extend(calls.by_body.get(&n).into_iter().flatten().copied());
                }
            }
            !seen.is_disjoint(&giving)
        };
        landings.everywhere = reaches(everywhere);
        landings.carriers = calls
            .on_map
            .iter()
            .filter(|(_, called)| reaches(called))
            .map(|(&map, _)| map)
            .collect();
        landings
    }

    /// Commands that run at `place`, `there` the map they already jumped
    /// to, each where [`Followed`] says the page is, as the compiler asks
    /// it. A page of the map called after the jump is pasted there —see
    /// `compile_call`—, so it is walked with the jump; one called before is
    /// a call, compiled as itself.
    fn walk(
        &mut self,
        place: Place,
        commands: &[Command],
        there: Option<i32>,
        in_cartridge: &impl Fn(i64) -> bool,
        by_id: &BTreeMap<i32, &Map>,
        commons: &BTreeMap<i32, CommonEvent>,
        calls: &mut Calls,
        depth: usize,
    ) {
        let map = match place {
            Place::Page(map) => Some(map.id),
            Place::Body(_) => None,
        };
        let start = Start {
            map: there.or(map),
            jumped: there.is_some(),
            sure: true,
        };
        let page_of = |map: i32, event: i32, page: i32| {
            let event = by_id.get(&map)?.events.iter().find(|e| e.id == event)?;
            let page = event.pages.get((page as usize).wrapping_sub(1))?;
            Some(&page.commands[..])
        };
        let followed = Followed::of(
            commands,
            start,
            &|n| Some(&commons.get(&n)?.commands[..]),
            &page_of,
            in_cartridge,
            &BTreeSet::new(),
        );
        let places: Vec<Option<i32>> = (0..commands.len())
            .map(|i| match followed.places.at(i).0 {
                Where::Own => there.or(map),
                Where::Other(to) => Some(to),
                Where::Unknown => None,
            })
            .collect();
        self.catch(
            commands,
            &places,
            &followed.recalled,
            there.is_none(),
            in_cartridge,
        );
        for (i, cmd) in commands.iter().enumerate() {
            let p = &cmd.parameters;
            // Where the commands that name a map's things find them; on a
            // map that is not known there is no table to note anything in,
            // and what is called is taken for this one's.
            let (on, _) = followed.places.at(i);
            let there = match on {
                Where::Own | Where::Unknown => there,
                Where::Other(to) => Some(to),
            };
            if cmd.code == CALL_EVENT && p.len() >= 2 && p[0] == 0 {
                match (there, place) {
                    (Some(to), _) => calls.on_map.entry(to).or_default().insert(p[1]),
                    (None, Place::Page(map)) => {
                        calls.on_map.entry(map.id).or_default().insert(p[1])
                    }
                    (None, Place::Body(n)) => calls.by_body.entry(n).or_default().insert(p[1]),
                };
                // One that gives an event a graphic has no shared body —it
                // would be nobody's event—: it is pasted into the page, and
                // the graphic is of the map the page is on by then.
                if let (Some(to), Place::Page(_), Some(common)) = (there, place, commons.get(&p[1]))
                {
                    if depth < CALL_MAX && calls.pasted.insert((p[1], to)) {
                        self.walk(
                            place,
                            &common.commands,
                            Some(to),
                            in_cartridge,
                            by_id,
                            commons,
                            calls,
                            depth + 1,
                        );
                    }
                }
                continue;
            }
            if on == Where::Unknown {
                continue;
            }
            if cmd.code == CALL_EVENT && p.len() >= 3 && p[0] == 1 && depth < CALL_MAX {
                let Some(to) = there else { continue };
                // The event with that id **there**, as RM2k looks it up on
                // the map it is on: see `MapEvents::after_jump`.
                if let Some(called) = page_of(to, p[1], p[2]) {
                    self.walk(
                        place,
                        called,
                        Some(to),
                        in_cartridge,
                        by_id,
                        commons,
                        calls,
                        depth + 1,
                    );
                }
                continue;
            }
            if cmd.code != MOVE_EVENT || p.len() < 4 {
                continue;
            }
            let on_event = p[0] as i64 != ROUTE_HERO;
            let Ok(route) = route::decode(&p[4..]) else {
                continue;
            };
            // "This event" is nobody on the other side.
            if let (Some(to), true) = (there, (1..ROUTE_HERO).contains(&(p[0] as i64))) {
                let sent = self.routes.entry(to).or_default();
                let sent = sent.entry(p[0]).or_default();
                sent.poses |= route::poses(route.iter().map(|(code, _)| *code));
                sent.moved |= route.iter().any(|(code, _)| !route::in_place(*code));
                sent.graphics.extend(
                    route
                        .iter()
                        .filter(|(code, extras)| *code == ROUTE_CHANGE_GRAPHIC && extras.len() >= 2)
                        .map(|(_, extras)| graphic_of(extras)),
                );
            }
            for (code, extras) in route {
                if code != ROUTE_CHANGE_GRAPHIC || extras.len() < 2 {
                    continue;
                }
                let graphic = graphic_of(&extras);
                match (there, place) {
                    (Some(to), _) => self.note(to, graphic, on_event),
                    // A page's own, numbered in its map as always.
                    (None, Place::Page(_)) => {}
                    // A body's on the hero: numbered in every map that runs
                    // it. On an event, a body has none to give it to.
                    (None, Place::Body(n)) if !on_event => {
                        let given = calls.graphics.entry(n).or_default();
                        if !given.contains(&graphic) {
                            given.push(graphic);
                        }
                    }
                    (None, Place::Body(_)) => {}
                }
            }
        }
    }

    /// Notes the graphics of the hero's routes that a jump of these commands
    /// may find still to be given: `places` is the map each command runs on,
    /// if it is known, and `own` whether they start on their page's.
    ///
    /// A route is done with them if the page waited for it; if another took
    /// its place; or, when nothing before them takes time, if a frame went
    /// by. Only a command that runs for certain after the `MoveEvent` counts,
    /// and a route or a jump in a body the commands call is not looked for:
    /// no game converted so far has one.
    fn catch(
        &mut self,
        commands: &[Command],
        places: &[Option<i32>],
        recalled: &[Option<i64>],
        own: bool,
        in_cartridge: &impl Fn(i64) -> bool,
    ) {
        let mut pending: Vec<Unfinished> = Vec::new();
        for (i, cmd) in commands.iter().enumerate() {
            for route in &mut pending {
                route.indent = route.indent.min(cmd.indent);
            }
            let certain = |route: &Unfinished| cmd.indent <= route.indent;
            match cmd.code {
                PROCEED_WITH_MOVEMENT => pending.retain(|r| !certain(r)),
                WAIT | SHOW_MESSAGE => pending.retain(|r| r.slow || !certain(r)),
                MOVE_EVENT if cmd.p(0) == Some(ROUTE_HERO) => {
                    pending.retain(|r| !certain(r));
                    let route = cmd.parameters.get(4..).map(route::decode);
                    let Some(Ok(route)) = route else { continue };
                    let gives = |(code, extras): &(i32, Vec<route::Extra>)| {
                        *code == ROUTE_CHANGE_GRAPHIC && extras.len() >= 2
                    };
                    let Some(last) = route.iter().rposition(gives) else {
                        continue;
                    };
                    let given = route.iter().filter(|c| gives(c));
                    pending.push(Unfinished {
                        graphics: given.map(|(_, extras)| graphic_of(extras)).collect(),
                        slow: route[..last].iter().any(|(code, _)| !route::instant(*code)),
                        indent: cmd.indent,
                    });
                }
                TELEPORT | RECALL_TO_LOCATION => {
                    let to = match cmd.code {
                        TELEPORT => cmd.p(0),
                        _ => recalled[i],
                    };
                    let Some(to) = to.filter(|&to| in_cartridge(to)) else {
                        continue;
                    };
                    let (from, to) = (places[i], to as i32);
                    if from == Some(to) {
                        continue;
                    }
                    for graphic in pending.iter().flat_map(|r| &r.graphics) {
                        if !self.caught.contains(graphic) {
                            self.caught.push(graphic.clone());
                        }
                        self.sides.insert(to);
                        self.note(to, graphic.clone(), false);
                        if let Some(from) = from {
                            self.sides.insert(from);
                            if own {
                                let given = self.given.entry(from).or_default();
                                given.insert(graphic.clone());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn note(&mut self, map: i32, graphic: Pair, on_event: bool) {
        let landed = self.landed.entry(map).or_default();
        if !landed.contains(&graphic) {
            landed.push(graphic.clone());
        }
        if on_event {
            self.on_events.entry(map).or_default().insert(graphic);
        }
    }

    /// Whether the map's table carries the bodies' graphics.
    fn carries(&self, map: i32) -> bool {
        self.everywhere || self.carriers.contains(&map)
    }

    /// The start of the map's table: see the module.
    fn table(&self, map: i32) -> Vec<Pair> {
        let mut table = self.associations.clone();
        if self.sides.contains(&map) {
            let shown = |g: &Pair| {
                self.carries(map) && self.bodies.contains(g)
                    || self.landed.get(&map).is_some_and(|l| l.contains(g))
                    || self.given.get(&map).is_some_and(|l| l.contains(g))
            };
            let caught = self.caught.iter().filter(|g| !self.bodies.contains(g));
            let aligned: Vec<&Pair> = (self.bodies.iter().chain(caught))
                .filter(|g| !self.associations.contains(g))
                .collect();
            // Nothing is kept in its place after the last one.
            let used = aligned.iter().rposition(|g| shown(g)).map_or(0, |k| k + 1);
            table.extend(aligned[..used].iter().map(|g| match shown(g) {
                true => (*g).clone(),
                false => nobody(),
            }));
        }
        let bodies = if self.carries(map) {
            &self.bodies[..]
        } else {
            &[]
        };
        for g in bodies
            .iter()
            .chain(self.landed.get(&map).into_iter().flatten())
        {
            if !table.contains(g) {
                table.push(g.clone());
            }
        }
        table
    }

    /// The table a map's pages start numbering from.
    pub fn graphics(&self, map: i32) -> Graphics {
        let mut graphics = Graphics::new(&self.table(map));
        if let Some(on) = self.on_events.get(&map) {
            graphics.on_events.extend(on.iter().cloned());
        }
        graphics
    }

    /// The events of `map` that pages of other maps send on a route after
    /// jumping to it, by index in its table, and what those routes do to
    /// each. The map's own pages say nothing of them. One that does not
    /// compile counts too: this is asked before any page is compiled.
    pub fn routes(&self, map: &Map) -> Vec<Landed> {
        let Some(routes) = self.routes.get(&map.id) else {
            return Vec::new();
        };
        let landed = |event: usize, sent: &Sent| Landed {
            event,
            poses: sent.poses,
            only_turns: !sent.moved,
            graphics: sent
                .graphics
                .iter()
                .filter_map(|(charset, index)| self.index(map.id, charset, *index))
                .collect(),
        };
        map.events
            .iter()
            .enumerate()
            .filter_map(|(k, e)| Some(landed(k, routes.get(&e.id)?)))
            .collect()
    }

    /// The index of a graphic in the table of the map a page jumped to, if
    /// it was gathered there.
    pub fn index(&self, map: i32, charset: &str, index: i32) -> Option<usize> {
        self.table(map)
            .iter()
            .position(|(c, i)| c == charset && *i == index)
    }

    /// The index of an association —see [`crate::indices::associations`]—:
    /// the same in every map's table, so it is what a body without a map
    /// can give an actor, parallel or not.
    pub fn index_of_association(&self, charset: &str, index: i32) -> Option<usize> {
        self.associations
            .iter()
            .position(|(c, i)| c == charset && *i == index)
    }

    /// Only the associations, for a parallel common event's body: it gets
    /// no landings —see the module—, but the associations are at the same
    /// index in every map's table.
    pub fn associations_only(&self) -> Landings {
        Landings {
            associations: self.associations.clone(),
            ..Default::default()
        }
    }

    /// The index of a graphic a common event's body gives before jumping:
    /// the same in every map that runs the body.
    pub fn index_in_bodies(&self, charset: &str, index: i32) -> Option<usize> {
        self.associations
            .iter()
            .chain(&self.bodies)
            .position(|(c, i)| c == charset && *i == index)
    }
}

/// The graphic a command 34 gives, from its operands.
fn graphic_of(extras: &[route::Extra]) -> Pair {
    (extras[0].text().to_string(), extras[1].int() as i32)
}

/// The commands of a common event, by number.
pub type CommonOf<'a> = dyn Fn(i32) -> Option<&'a [Command]> + 'a;

/// The commands of page `page` —from 1— of event `event` of map `map`.
pub type PageOf<'a> = dyn Fn(i32, i32, i32) -> Option<&'a [Command]> + 'a;

/// Where a page, or a body in one, starts.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    /// The map, if it is known: a common event's shared body runs on any.
    pub map: Option<i32>,
    /// Whether it got there by a jump.
    pub jumped: bool,
    /// Whether it is there for certain.
    pub sure: bool,
}

/// On which map a page is at each of its commands, by
/// [`rm2k_rules::whereabouts`], with where each of its jumps goes: a
/// `Teleport`, to the map it names, if the cartridge has it —if not, a
/// message says so and the page goes on where it is—; a `RecallToLocation`,
/// to the constant the page put in its variable, if it did; and a call, to
/// where what it calls leads.
///
/// The compiler, the route graphics' table and the panoramas' list ask this
/// one, and have to agree: a number in the list of a map the page is not on
/// is another thing's.
///
/// **Where a call leads.** A frame is of no map in RM2k: what is called
/// jumps, and the caller goes on on the other side. The Longing Ribbon's
/// longest talk, map 20's event 13, jumps to map 64 and calls the page that
/// fights there and jumps back, and then moves map 20's events: until
/// 2026-12-18 they were looked for on map 64. It counts if the body ends on
/// one map whichever way it went. One that may jump or not, a door that asks
/// for its key, leaves the page where it was, as always. Nested calls count,
/// as deep as [`CALL_MAX`]; one by a variable does not.
#[derive(Clone, Debug)]
pub struct Followed {
    pub places: Whereabouts,
    /// By command, the map a `RecallToLocation` goes to: the last constant
    /// the page put in its variable, in the list's order, or the map it was
    /// on when a `MemorizeLocation` noted it there.
    pub recalled: Vec<Option<i64>>,
}

impl Followed {
    /// `skipped` are the calls that do not run, by index: they lead nowhere.
    pub fn of<'a>(
        commands: &[Command],
        start: Start,
        common_of: &CommonOf<'a>,
        page_of: &PageOf<'a>,
        in_cartridge: &dyn Fn(i64) -> bool,
        skipped: &BTreeSet<usize>,
    ) -> Followed {
        let follower = Follower {
            common_of,
            page_of,
            in_cartridge,
        };
        follower.follow(commands, start, skipped, &mut HashMap::new(), 0)
    }
}

/// What each body was found to lead to: the map it was called on, and the
/// call's event and page, or the common event and none. The Frozen World's
/// battle calls the same pages dozens of times, six deep.
type Led = HashMap<(Option<i32>, i32, Option<i32>), Option<i32>>;

struct Follower<'a, 'b> {
    common_of: &'b CommonOf<'a>,
    page_of: &'b PageOf<'a>,
    in_cartridge: &'b dyn Fn(i64) -> bool,
}

impl Follower<'_, '_> {
    fn follow(
        &self,
        commands: &[Command],
        start: Start,
        skipped: &BTreeSet<usize>,
        known: &mut Led,
        depth: usize,
    ) -> Followed {
        let lines: Vec<Line> = commands.iter().map(Command::line).collect();
        let recalls = commands.iter().any(|c| c.code == RECALL_TO_LOCATION);
        let mut recalled = if recalls {
            recalled_maps(commands, |_| None)
        } else {
            vec![None; commands.len()]
        };
        let mut places = self.places(commands, &lines, start, &recalled, skipped, known, depth);
        if recalls && commands.iter().any(|c| c.code == MEMORIZE_LOCATION) {
            // Which map a `MemorizeLocation` notes is known once the page is
            // followed up to it, and where its recall goes, after.
            recalled = recalled_maps(commands, |i| match places.at(i) {
                (Where::Own, true) if start.sure => start.map,
                (Where::Other(to), true) => Some(to),
                _ => None,
            });
            places = self.places(commands, &lines, start, &recalled, skipped, known, depth);
        }
        Followed { places, recalled }
    }

    #[allow(clippy::too_many_arguments)]
    fn places(
        &self,
        commands: &[Command],
        lines: &[Line],
        start: Start,
        recalled: &[Option<i64>],
        skipped: &BTreeSet<usize>,
        known: &mut Led,
        depth: usize,
    ) -> Whereabouts {
        Whereabouts::of(lines, |i, from| {
            let on = match from {
                Where::Own => start.map,
                Where::Other(map) => Some(map),
                Where::Unknown => None,
            };
            let cmd = &commands[i];
            let to = match cmd.code {
                TELEPORT => cmd.p(0).filter(|&to| (self.in_cartridge)(to))? as i32,
                RECALL_TO_LOCATION => match recalled[i].filter(|&to| (self.in_cartridge)(to)) {
                    Some(to) => to as i32,
                    None => return Some(Where::Unknown),
                },
                CALL_EVENT if !skipped.contains(&i) => self.led(cmd, on, known, depth)?,
                _ => return None,
            };
            // The map it started on: having left it, RM2k's frame is nobody's
            // there; but a body that was called after a jump was nobody's
            // from the start, and is back where it was.
            match from {
                _ if start.map != Some(to) => Some(Where::Other(to)),
                Where::Own if !start.jumped || start.sure => None,
                _ if start.jumped && start.sure => Some(Where::Own),
                _ => Some(Where::Other(to)),
            }
        })
    }

    /// Where a `CallEvent` made on map `on` leaves the page: see
    /// [`Followed`].
    fn led(&self, cmd: &Command, on: Option<i32>, known: &mut Led, depth: usize) -> Option<i32> {
        if cmd.code != CALL_EVENT || depth >= CALL_MAX {
            return None;
        }
        let (key, body) = match (cmd.p(0)?, cmd.p(1)? as i32) {
            (0, n) => ((on, n, None), (self.common_of)(n)?),
            (1, event) => {
                let page = cmd.p(2)? as i32;
                let body = (self.page_of)(on?, event, page)?;
                ((on, event, Some(page)), body)
            }
            _ => return None,
        };
        if let Some(&to) = known.get(&key) {
            return to;
        }
        // Two that call each other, as Vampires Dawn has: nowhere, for now.
        known.insert(key, None);
        // Most jump nowhere, and need not be followed.
        let moves = |c: &Command| matches!(c.code, TELEPORT | RECALL_TO_LOCATION | CALL_EVENT);
        let to = if body.iter().any(moves) {
            let start = Start {
                map: on,
                jumped: false,
                sure: true,
            };
            let body = self.follow(body, start, &BTreeSet::new(), known, depth + 1);
            match body.places.end() {
                Some(Where::Other(to)) => Some(to),
                _ => None,
            }
        } else {
            None
        };
        known.insert(key, to);
        to
    }
}

/// By command, the map each `RecallToLocation` goes to: see
/// [`Followed::recalled`]. `on` is the map a command runs on, if it is known.
fn recalled_maps(commands: &[Command], on: impl Fn(usize) -> Option<i32>) -> Vec<Option<i64>> {
    let mut constants = HashMap::new();
    commands
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let to = (c.code == RECALL_TO_LOCATION)
                .then(|| constants.get(&c.p(0)?).copied())
                .flatten();
            note_constant(c, &mut constants);
            if let (MEMORIZE_LOCATION, Some(number), Some(map)) = (c.code, c.p(0), on(i)) {
                constants.insert(number, map.into());
            }
            to
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codes::{
        COND_BRANCH, COND_ELSE, COND_END, END_EVENT_PROCESSING, GAME_OVER, JUMP_TO_LABEL, LABEL,
    };
    use crate::game::{Condition, Event, Page};

    fn page(trigger: i32, commands: Vec<Command>) -> Page {
        Page {
            trigger,
            layer: 1,
            move_type: 0,
            move_frequency: 3,
            move_speed: 3,
            animation_type: 0,
            character_name: String::new(),
            character_index: 0,
            character_pattern: 1,
            commands,
            route: vec![],
            route_switches: Vec::new(),
            route_repeat: false,
            route_skippable: false,
            condition: Condition::default(),
            id: 1,
            translucent: false,
            overlap_forbidden: false,
        }
    }

    fn map(id: i32, pages: Vec<Page>) -> Map {
        Map {
            id,
            events: vec![Event {
                id: 1,
                x: 0,
                y: 0,
                pages,
                starting: None,
            }],
        }
    }

    /// `MoveEvent` on `target` with command 34 to that CharSet and index.
    fn graphic(target: i32, name: &str, index: i32) -> Command {
        let mut p = vec![target, 8, 0, 0, ROUTE_CHANGE_GRAPHIC, name.len() as i32];
        p.extend(name.bytes().map(i32::from));
        p.push(index);
        Command::new(MOVE_EVENT, 0, "", p)
    }

    fn teleport(to: i32) -> Command {
        Command::new(TELEPORT, 0, "", vec![to, 1, 1])
    }

    fn call(common: i32) -> Command {
        Command::new(CALL_EVENT, 0, "", vec![0, common, 0])
    }

    fn body(commands: Vec<Command>) -> CommonEvent {
        CommonEvent {
            trigger: 5,
            switch_flag: false,
            switch_id: 1,
            commands,
        }
    }

    /// A call leads where the body it calls certainly ends, whichever way it
    /// went, through what it calls in turn. A jump in a branch, or an end
    /// before it, and it is not certain.
    #[test]
    fn a_call_leads_where_its_body_certainly_jumps() {
        let at = |indent: i32, c: Command| Command { indent, ..c };
        let code = |code: i32| Command::new(code, 0, "", vec![]);
        let leads = |commands: Vec<Command>| {
            let commons = BTreeMap::from([
                (5, body(commands)),
                (6, body(vec![teleport(3)])),
                (7, body(vec![call(8)])),
                (8, body(vec![call(7), teleport(3)])),
            ]);
            let there = map(3, vec![page(0, vec![teleport(1)])]);
            let page_of = |m: i32, event: i32, page: i32| {
                (m == 3 && event == 1 && page == 1).then(|| &there.events[0].pages[0].commands[..])
            };
            Follower {
                common_of: &|n| Some(&commons.get(&n)?.commands[..]),
                page_of: &page_of,
                in_cartridge: &|m| m == 1 || m == 3,
            }
            .led(&call(5), Some(1), &mut HashMap::new(), 0)
        };
        assert_eq!(leads(vec![teleport(3)]), Some(3));
        assert_eq!(leads(vec![teleport(3), teleport(1)]), Some(1));
        assert_eq!(leads(vec![call(6)]), Some(3));
        assert_eq!(leads(vec![call(7)]), Some(3), "two that call each other");
        // The page of the map it is on by then.
        let there = Command::new(CALL_EVENT, 0, "", vec![1, 1, 1]);
        assert_eq!(leads(vec![there.clone()]), None);
        assert_eq!(leads(vec![teleport(3), there]), Some(1));
        assert_eq!(leads(vec![]), None);
        assert_eq!(leads(vec![teleport(9)]), None, "not in the cartridge");
        let branch = || vec![code(COND_BRANCH), at(1, teleport(3)), code(COND_END)];
        assert_eq!(leads(branch()), None);
        assert_eq!(leads([branch(), vec![teleport(3)]].concat()), Some(3));
        let ends = |ends: i32| {
            leads(vec![
                code(COND_BRANCH),
                at(1, code(ends)),
                code(COND_END),
                teleport(3),
            ])
        };
        assert_eq!(ends(END_EVENT_PROCESSING), None);
        assert_eq!(ends(GAME_OVER), Some(3), "nobody comes back from it");
        let label = |jumps: i32| leads(vec![code(jumps), teleport(3), code(LABEL)]);
        assert_eq!(label(JUMP_TO_LABEL), None);
        assert_eq!(label(LABEL), Some(3), "nothing jumps to it");
        assert_eq!(leads(vec![teleport(3), code(RECALL_TO_LOCATION)]), None);
    }

    /// A body called on the map its caller jumped to, which jumps to that
    /// same map in a branch, is there whichever way it went: The Longing
    /// Ribbon's balcony, called from the map of its other door.
    #[test]
    fn a_called_body_that_jumps_to_the_map_it_is_on_is_still_there() {
        let code = |code: i32| Command::new(code, 0, "", vec![]);
        let at_the_end = |jumped: bool, sure: bool, away: &[Command]| {
            let within = away.iter().map(|c| Command {
                indent: 1,
                ..c.clone()
            });
            let body: Vec<Command> = [code(COND_BRANCH)]
                .into_iter()
                .chain(within)
                .chain([code(COND_END)])
                .collect();
            let start = Start {
                map: Some(3),
                jumped,
                sure,
            };
            let none = BTreeSet::new();
            Followed::of(&body, start, &|_| None, &|_, _, _| None, &|_| true, &none)
                .places
                .end()
        };
        let same = [teleport(3)];
        let and_back = [teleport(1), teleport(3)];
        assert_eq!(at_the_end(true, true, &same), Some(Where::Own));
        assert_eq!(at_the_end(true, true, &and_back), Some(Where::Own));
        // Where it only may be there, the jump makes it certain.
        assert_eq!(at_the_end(true, false, &same), None);
        // And a page that left its own map comes back as nobody's.
        assert_eq!(at_the_end(false, true, &same), Some(Where::Own));
        assert_eq!(at_the_end(false, true, &and_back), None);
    }

    fn pair(name: &str, index: i32) -> Pair {
        (name.to_string(), index)
    }

    fn gather(
        maps: &[Map],
        commons: &BTreeMap<i32, CommonEvent>,
        associations: &[Pair],
    ) -> Landings {
        Landings::gather(maps, commons, associations, &BTreeSet::new(), |m| {
            m == 1 || m == 3
        })
    }

    #[test]
    fn a_graphic_after_a_jump_goes_to_the_destination_after_the_associations() {
        let grid = map(
            3,
            vec![page(0, vec![teleport(1), graphic(10001, "Plates1", 6)])],
        );
        let battle = map(1, vec![]);
        let l = gather(&[battle, grid], &BTreeMap::new(), &[pair("CarRED", 0)]);
        assert_eq!(l.index(1, "Plates1", 6), Some(1));
        assert_eq!(
            l.index(3, "Plates1", 6),
            None,
            "the grid's own pages number it there"
        );
        assert_eq!(
            l.graphics(1).pairs,
            vec![pair("CarRED", 0), pair("Plates1", 6)]
        );
        assert!(
            l.graphics(1).on_events.is_empty(),
            "the hero's: only he shows it"
        );
    }

    /// A route after a jump is for the event with that id on the other map,
    /// and says what it can make it show there; before the jump, or on the
    /// hero, nothing.
    #[test]
    fn a_route_after_a_jump_is_the_destination_s_event_s() {
        let walk =
            |who: i32, command: i32| Command::new(MOVE_EVENT, 0, "", vec![who, 8, 0, 0, command]);
        let maps = [
            map(
                1,
                vec![page(
                    0,
                    vec![walk(1, 0), teleport(2), walk(1, 2), walk(10001, 1), call(5)],
                )],
            ),
            map(2, vec![page(0, vec![])]),
        ];
        let commons = BTreeMap::from([(5, body(vec![walk(1, 15), walk(9, 12)]))]);
        let l = Landings::gather(&maps, &commons, &[], &BTreeSet::new(), |_| true);
        assert_eq!(l.routes(&maps[0]), []);
        let there = Landed {
            event: 0,
            poses: 0b0100 | 0b1000 << 4 | route::POSES_STEPS,
            only_turns: false,
            graphics: vec![],
        };
        assert_eq!(l.routes(&maps[1]), [there]);
    }

    /// It says the graphics too, as the destination's table numbers them,
    /// and whether they only turn it.
    #[test]
    fn the_routes_after_a_jump_say_their_graphics_and_who_is_only_turned() {
        let turn = |who: i32| Command::new(MOVE_EVENT, 0, "", vec![who, 8, 0, 0, 12, 23, 13]);
        let maps = [
            map(
                1,
                vec![page(
                    0,
                    vec![
                        teleport(2),
                        graphic(10001, "A", 0),
                        graphic(1, "B", 3),
                        turn(2),
                    ],
                )],
            ),
            Map {
                events: [1, 2, 3]
                    .map(|id| Event {
                        id,
                        x: 0,
                        y: 0,
                        pages: vec![page(0, vec![])],
                        starting: None,
                    })
                    .into(),
                ..map(2, vec![])
            },
        ];
        let l = Landings::gather(&maps, &BTreeMap::new(), &[], &BTreeSet::new(), |_| true);
        let said = l.routes(&maps[1]);
        let said: Vec<_> = said
            .iter()
            .map(|s| (s.event, s.only_turns, &s.graphics[..]))
            .collect();
        assert_eq!(said, [(0, false, &[1][..]), (1, true, &[][..])]);
    }

    #[test]
    fn neither_before_the_jump_nor_on_the_same_map_nor_from_a_parallel() {
        let m = map(
            3,
            vec![
                page(
                    0,
                    vec![graphic(10001, "A", 0), teleport(3), graphic(10001, "B", 0)],
                ),
                page(TRIGGER_PARALLEL, vec![teleport(1), graphic(10001, "C", 0)]),
                page(0, vec![teleport(9), graphic(10001, "D", 0)]),
            ],
        );
        let l = gather(&[m], &BTreeMap::new(), &[]);
        assert_eq!(l.graphics(1).pairs, vec![]);
        assert_eq!(l.graphics(3).pairs, vec![]);
        assert_eq!(l.index(9, "D", 0), None, "map 9 is not in the cartridge");
    }

    /// The Longing Ribbon's battle, common event 6: whoever falls goes up in
    /// flames, an event of the map the page that calls it jumped to.
    #[test]
    fn what_a_common_event_gives_an_event_after_a_jump_goes_there_too() {
        let commons = BTreeMap::from([(6, body(vec![graphic(3, "Flames", 6)]))]);
        let m = map(3, vec![page(0, vec![teleport(1), call(6)])]);
        let l = gather(&[m], &commons, &[]);
        assert_eq!(l.graphics(1).pairs, vec![pair("Flames", 6)]);
        assert_eq!(l.graphics(3).pairs, vec![]);
    }

    /// The `else` of a branch that jumped is on the page's own map, whose
    /// own table numbers it.
    #[test]
    fn nor_where_the_page_did_not_jump() {
        let at = |indent: i32, c: Command| Command { indent, ..c };
        let m = map(
            3,
            vec![page(
                0,
                vec![
                    Command::new(COND_BRANCH, 0, "", vec![]),
                    at(1, teleport(1)),
                    at(1, graphic(10001, "There", 0)),
                    Command::new(COND_ELSE, 0, "", vec![]),
                    at(1, graphic(10001, "Here", 0)),
                    Command::new(COND_END, 0, "", vec![]),
                ],
            )],
        );
        let l = gather(&[m], &BTreeMap::new(), &[]);
        assert_eq!(l.graphics(1).pairs, vec![pair("There", 0)]);
    }

    #[test]
    fn a_page_called_after_the_jump_is_walked_with_it() {
        // The called page is the destination's event 1, which RM2k looks up
        // on the map it is on, and not the page's own map's event 1.
        let mut m = map(
            3,
            vec![page(
                0,
                vec![teleport(1), Command::new(CALL_EVENT, 0, "", vec![1, 1, 2])],
            )],
        );
        m.events[0]
            .pages
            .push(page(0, vec![graphic(10001, "Wrong", 1)]));
        let there = map(
            1,
            vec![page(0, vec![]), page(0, vec![graphic(10001, "F", 1)])],
        );
        let l = gather(&[m, there], &BTreeMap::new(), &[]);
        assert_eq!(l.index(1, "F", 1), Some(0));
        assert_eq!(l.index(1, "Wrong", 1), None);
    }

    #[test]
    fn a_common_event_that_jumps_numbers_there() {
        let commons = BTreeMap::from([(4, body(vec![teleport(3), graphic(10001, "G", 0)]))]);
        let l = gather(&[], &commons, &[]);
        assert_eq!(l.graphics(3).pairs, vec![pair("G", 0)]);
    }

    #[test]
    fn a_body_s_graphic_goes_after_the_associations_where_it_is_called() {
        // Common event 18 is called from map 3 through common event 17; map
        // 1 calls neither. The body's graphic is index 1 in map 3, as
        // `index_in_bodies` says, and map 1 does not carry it.
        let commons = BTreeMap::from([
            (17, body(vec![call(18)])),
            (18, body(vec![graphic(10001, "Lutine", 0)])),
        ]);
        let item_screen = map(
            3,
            vec![page(0, vec![call(17), teleport(1), graphic(10001, "X", 0)])],
        );
        let other = map(1, vec![page(0, vec![graphic(10001, "Own", 0)])]);
        let l = gather(&[other, item_screen], &commons, &[pair("Car", 0)]);
        assert_eq!(l.index_in_bodies("Lutine", 0), Some(1));
        assert_eq!(l.graphics(3).pairs, vec![pair("Car", 0), pair("Lutine", 0)]);
        assert_eq!(l.graphics(1).pairs, vec![pair("Car", 0), pair("X", 0)]);
    }

    #[test]
    fn a_body_an_automatic_one_reaches_is_carried_by_every_map() {
        let commons = BTreeMap::from([(18, body(vec![graphic(10001, "Lutine", 0)]))]);
        let l = Landings::gather(
            &[map(1, vec![])],
            &commons,
            &[],
            &BTreeSet::from([18]),
            |m| m == 1,
        );
        assert_eq!(l.graphics(1).pairs, vec![pair("Lutine", 0)]);
        assert_eq!(l.graphics(5).pairs, vec![pair("Lutine", 0)]);
    }

    #[test]
    fn one_given_to_an_event_is_noted_as_such() {
        let m = map(3, vec![page(0, vec![teleport(1), graphic(4, "E", 2)])]);
        let l = gather(&[m], &BTreeMap::new(), &[]);
        assert!(l.graphics(1).on_events.contains(&pair("E", 2)));
    }

    /// The hero's route a jump catches is read on both maps, so its graphic
    /// has one index: ABL's map 12, whose graphic was 1 in its own table,
    /// and map 14, where 1 was another.
    #[test]
    fn a_graphic_a_jump_catches_has_the_same_index_on_both_maps() {
        let own = page(0, vec![graphic(5, "Teeth", 6)]);
        let maps = [
            map(
                1,
                vec![page(0, vec![graphic(10001, "None", 3), teleport(3)])],
            ),
            map(3, vec![own]),
            // Lands something on map 1, and catches another graphic.
            map(
                4,
                vec![page(0, vec![teleport(1), graphic(10001, "Guest", 0)])],
            ),
            map(
                5,
                vec![page(0, vec![graphic(10001, "Crown", 7), teleport(6)])],
            ),
        ];
        let l = Landings::gather(&maps, &BTreeMap::new(), &[], &BTreeSet::new(), |_| true);
        assert_eq!(l.graphics(1).pairs, [pair("None", 3), pair("Guest", 0)]);
        assert_eq!(l.graphics(3).pairs, [pair("None", 3)]);
        // The first kept in its place, where nobody shows it.
        assert_eq!(l.graphics(5).pairs, [nobody(), pair("Crown", 7)]);
        assert_eq!(l.graphics(6).pairs, [nobody(), pair("Crown", 7)]);
        assert_eq!(l.graphics(4).pairs, []);
    }

    /// On a parallel page too, and in a body, whose graphics every map that
    /// runs it carries at the same index.
    #[test]
    fn a_jump_catches_a_route_of_a_parallel_page_and_of_a_body() {
        let caught = || vec![graphic(10001, "None", 3), teleport(3)];
        let maps = [
            map(1, vec![page(TRIGGER_PARALLEL, caught())]),
            map(2, vec![page(0, vec![call(5)])]),
            map(3, vec![]),
        ];
        let commons = BTreeMap::from([(
            5,
            body(vec![
                graphic(10001, "Other", 0),
                graphic(10001, "Body", 1),
                teleport(3),
            ]),
        )]);
        let l = Landings::gather(&maps, &commons, &[], &BTreeSet::new(), |_| true);
        assert_eq!(
            l.graphics(3).pairs,
            [nobody(), pair("Body", 1), pair("None", 3)]
        );
        assert_eq!(l.index_in_bodies("Body", 1), Some(1));
        assert_eq!(l.graphics(2).pairs, [pair("Other", 0), pair("Body", 1)]);
        assert_eq!(l.index(1, "None", 3), Some(2));
    }

    /// What is given by then is not caught.
    #[test]
    fn a_route_that_gave_its_graphic_before_the_jump_is_not_caught() {
        let code = |code: i32, indent: i32| Command::new(code, indent, "", vec![0]);
        let caught = |between: Vec<Command>, slow: bool| {
            let mut route = graphic(10001, "None", 3);
            if slow {
                route.parameters.insert(4, 2);
            }
            let commands = [vec![route], between, vec![teleport(3)]].concat();
            let maps = [map(1, vec![page(0, commands)]), map(3, vec![])];
            let l = Landings::gather(&maps, &BTreeMap::new(), &[], &BTreeSet::new(), |_| true);
            l.index(3, "None", 3).is_some()
        };
        assert!(caught(vec![], false));
        assert!(!caught(vec![code(WAIT, 0)], false));
        assert!(caught(vec![code(WAIT, 0)], true));
        assert!(!caught(vec![code(PROCEED_WITH_MOVEMENT, 0)], true));
        assert!(!caught(vec![graphic(10001, "", 0)], false));
        // In a branch, it may not have waited.
        let branch = vec![code(COND_BRANCH, 0), code(WAIT, 1), code(COND_END, 0)];
        assert!(caught(branch, false));
        // On the same map there is one table.
        let maps = [map(
            1,
            vec![page(0, vec![graphic(10001, "None", 3), teleport(1)])],
        )];
        let l = Landings::gather(&maps, &BTreeMap::new(), &[], &BTreeSet::new(), |_| true);
        assert_eq!(l.graphics(1).pairs, []);
    }
}
