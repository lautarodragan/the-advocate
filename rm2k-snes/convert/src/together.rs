//! Which of a map's `ShowPicture` pictures can be on the screen at the same
//! time, from its commands: what lets the ones that never are take turns in
//! the same tiles of the sprite bank —`in_turns` in [`crate::pictures`]—.
//!
//! **A pair is apart only if every path through the commands says so**: what
//! is not known counts as together, and a map whose commands cannot be
//! followed has every pair together. Each page is walked with its branches,
//! its loops, its labels and its calls, carrying which picture each number may
//! have up. What a foreground page leaves up is there when any other starts;
//! and a parallel page runs with all of them, so what it shows is together
//! with everything any other shows. So is a page of another map that jumps to
//! this one, from there on: see [`Visitors`].
//!
//! **A picture the console does not draw is not up**: one at a transparency
//! of `PIC_HIDDEN` or more, in the runtime's picture_far.s, which is how many
//! games take one down without erasing it. The Longing Ribbon's second
//! `Title` stays so under every card of its credits. One on its way there is
//! up until the commands have waited for as long as its move takes.
//!
//! **One that another replaces, or that is erased, is up until time passes**:
//! a tenth of a second, the least a `Wait` can ask for. A picture that takes
//! its turn is uploaded when it is shown, in the vblanks after it, so a face
//! that another replaces on the spot, or the steps of a walk, would blink:
//! those are together, and are all kept in the bank or none.

use crate::game::{Command, GameMap};
use rm2k_snes_events::codes::*;
use std::collections::{BTreeMap, BTreeSet};

/// A picture as the commands name it: its number and its name in lowercase.
pub type Shown = (i32, String);

/// From this transparency up a picture is not drawn: `PIC_HIDDEN` in the
/// runtime's picture_far.s.
const HIDDEN: i32 = 76;

/// Which pictures can be up together: see the module.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Together {
    /// The ones some command that was followed shows.
    known: BTreeSet<Shown>,
    pairs: BTreeSet<(Shown, Shown)>,
    /// Whether some command could not be followed.
    unknown: bool,
}

impl Together {
    /// Whether `a` and `b` can be on the screen at once.
    pub fn are(&self, a: &Shown, b: &Shown) -> bool {
        self.unknown
            || a == b
            || !self.known.contains(a)
            || !self.known.contains(b)
            || self.pairs.contains(&ordered(a, b))
    }
}

fn ordered(a: &Shown, b: &Shown) -> (Shown, Shown) {
    match a <= b {
        true => (a.clone(), b.clone()),
        false => (b.clone(), a.clone()),
    }
}

/// How a picture may be up. In the order of what wins when two paths meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Up {
    /// Shown, and not drawn: a move can bring it back.
    Hidden,
    /// Erased, or another took its number: drawn for so many tenths more.
    Gone(i32),
    /// On its way to not being drawn, in so many tenths.
    Fading(i32),
    Seen,
}

/// Which pictures may be up at a point of the commands, and how; and the maps
/// the page may be on there.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct State {
    up: BTreeMap<Shown, Up>,
    on: BTreeSet<i32>,
    /// Whether the page's event is surely erased: nothing of it runs again
    /// until the map is entered anew, with no picture.
    erased: bool,
}

/// `from` into `into`, and whether it changed anything.
fn join(into: &mut State, from: &State) -> bool {
    let maps = into.on.len();
    into.on.extend(&from.on);
    let mut changed = into.on.len() > maps || into.erased && !from.erased;
    into.erased &= from.erased;
    for (picture, &up) in &from.up {
        match into.up.get_mut(picture) {
            Some(had) if *had >= up => {}
            Some(had) => {
                *had = up;
                changed = true;
            }
            None => {
                into.up.insert(picture.clone(), up);
                changed = true;
            }
        }
    }
    changed
}

/// `tenths` of a second go by.
fn wait(state: &mut State, tenths: i32) {
    if tenths <= 0 {
        return;
    }
    state.up.retain(|_, up| match up {
        Up::Gone(left) => {
            *left -= tenths;
            *left > 0
        }
        Up::Fading(left) => {
            *left -= tenths;
            if *left <= 0 {
                *up = Up::Hidden;
            }
            true
        }
        _ => true,
    });
}

/// The pictures of number `n` come down.
fn take_down(state: &mut State, n: i32) {
    state.up.retain(|(number, _), up| {
        if *number == n {
            match *up {
                Up::Hidden => return false,
                Up::Seen | Up::Fading(_) => *up = Up::Gone(1),
                Up::Gone(_) => {}
            }
        }
        true
    });
}

/// The cartridge's maps, and which foreground pages of them can jump to each
/// other one and go on there, by its id: what they show then is that map's.
/// Where a page can jump is over what it can reach: its calls, those of the
/// maps it jumps to, and every branch.
#[derive(Debug, Default)]
pub struct Visitors<'a> {
    maps: BTreeMap<i32, &'a GameMap>,
    pages: BTreeMap<i32, Vec<(i32, i32, &'a [Command])>>,
}

impl<'a> Visitors<'a> {
    pub fn of(
        maps: &[&'a GameMap],
        cases: &'a [(i32, Vec<Command>)],
        commons: &'a BTreeMap<i32, Vec<Command>>,
    ) -> Visitors<'a> {
        let mut out = Visitors {
            maps: maps.iter().map(|&m| (m.id, m)).collect(),
            pages: BTreeMap::new(),
        };
        let pages = maps.iter().flat_map(|&m| {
            m.events.iter().flat_map(move |e| {
                (e.pages.iter())
                    .filter(|p| p.trigger != TRIGGER_PARALLEL)
                    .map(move |p| (m.id, e.id, p.commands.as_slice()))
            })
        });
        let cases = cases.iter().map(|(m, c)| (*m, 0, c.as_slice()));
        for (own, this, commands) in pages.chain(cases) {
            for to in out.reached(own, this, commands, commons) {
                if to != own {
                    out.pages.entry(to).or_default().push((own, this, commands));
                }
            }
        }
        out
    }

    /// The maps a page of `own` can be on.
    fn reached(
        &self,
        own: i32,
        this: i32,
        commands: &'a [Command],
        commons: &'a BTreeMap<i32, Vec<Command>>,
    ) -> BTreeSet<i32> {
        let mut on = BTreeSet::from([own]);
        loop {
            let before = on.len();
            let mut seen = BTreeSet::new();
            let mut left = vec![(commands, this)];
            while let Some((commands, this)) = left.pop() {
                if !seen.insert(commands.as_ptr() as usize) {
                    continue;
                }
                for c in commands {
                    match (c.code, c.parameters.as_slice()) {
                        (TELEPORT, [to, ..]) if self.maps.contains_key(to) => {
                            on.insert(*to);
                        }
                        (CALL_EVENT, [0, n, ..]) => {
                            left.extend(commons.get(n).map(|c| (c.as_slice(), this)));
                        }
                        (CALL_EVENT, [1, event, page, ..]) => {
                            let id = if *event == THIS_EVENT { this } else { *event };
                            let maps = on.iter().filter_map(|m| self.maps.get(m));
                            left.extend(maps.filter_map(|m| page_of(m, id, *page)));
                        }
                        _ => {}
                    }
                }
            }
            if on.len() == before {
                return on;
            }
        }
    }
}

/// Page `page` of event `id` of `map`, with the event.
fn page_of(map: &GameMap, id: i32, page: i32) -> Option<(&[Command], i32)> {
    let event = map.events.iter().find(|e| e.id == id)?;
    let page = event.pages.iter().find(|p| p.id == page)?;
    Some((page.commands.as_slice(), id))
}

struct Walk<'a> {
    map: &'a GameMap,
    maps: &'a BTreeMap<i32, &'a GameMap>,
    commons: &'a BTreeMap<i32, Vec<Command>>,
    out: Together,
    /// Every picture drawn at some point of the page being walked.
    seen: BTreeSet<Shown>,
    /// Everything that may be up at some point of it.
    any: State,
    /// What each list of commands, by where it is, leaves up from each state.
    /// And which it draws on the way.
    done: BTreeMap<(usize, i32, State), (State, BTreeSet<Shown>)>,
    /// The pictures drawn since the list being walked started.
    drawn: BTreeSet<Shown>,
    /// The lists that touch a picture, by where they are.
    touching: BTreeMap<usize, bool>,
    /// The lists being walked, each called by the one before it.
    calls: Vec<usize>,
}

/// The markers a command's bodies start and end with, if it has bodies: they
/// come at its own indent.
fn markers(code: i32) -> Option<(&'static [i32], i32)> {
    Some(match code {
        COND_BRANCH => (&[COND_ELSE], COND_END),
        SHOW_CHOICE => (&[SHOW_CHOICE_OPTION], SHOW_CHOICE_END),
        ENEMY_ENCOUNTER => (
            &[VICTORY_HANDLER, ESCAPE_HANDLER, DEFEAT_HANDLER],
            END_BATTLE,
        ),
        OPEN_SHOP => (&[SHOP_TRANSACTION, SHOP_NO_TRANSACTION], SHOP_END),
        SHOW_INN => (&[INN_STAY, INN_NO_STAY], INN_END),
        _ => return None,
    })
}

/// Where each command can go on to: every way it can, and some it cannot
/// —from one body of a branch into the next—, which only keeps more together.
/// The list's length is its end.
fn next_of(commands: &[Command]) -> Vec<Vec<usize>> {
    let end = commands.len();
    // The first at `indent` or less from `i` on that `is`.
    let after = |i: usize, indent: i32, is: &dyn Fn(i32) -> bool| {
        (i + 1..end)
            .take_while(|&k| commands[k].indent >= indent)
            .find(|&k| commands[k].indent == indent && is(commands[k].code))
    };
    (0..end)
        .map(|i| {
            let c = &commands[i];
            let mut to = vec![i + 1];
            if let Some((bodies, close)) = markers(c.code) {
                for k in i + 1..end {
                    let d = &commands[k];
                    if d.indent < c.indent {
                        break;
                    }
                    if d.indent == c.indent && bodies.contains(&d.code) {
                        to.push(k);
                    }
                    if d.indent == c.indent && d.code == close {
                        to.push(k);
                        break;
                    }
                }
            }
            match c.code {
                COND_ELSE => to.extend(after(i, c.indent, &|k| k == COND_END)),
                SHOW_CHOICE_OPTION => to.extend(after(i, c.indent, &|k| k == SHOW_CHOICE_END)),
                VICTORY_HANDLER | ESCAPE_HANDLER | DEFEAT_HANDLER => {
                    to.extend(after(i, c.indent, &|k| k == END_BATTLE))
                }
                SHOP_TRANSACTION | SHOP_NO_TRANSACTION => {
                    to.extend(after(i, c.indent, &|k| k == SHOP_END))
                }
                INN_STAY | INN_NO_STAY => to.extend(after(i, c.indent, &|k| k == INN_END)),
                JUMP_TO_LABEL => {
                    let label = c.parameters.first();
                    let at: Vec<usize> = (0..end)
                        .filter(|&k| {
                            commands[k].code == LABEL && commands[k].parameters.first() == label
                        })
                        .collect();
                    if !at.is_empty() {
                        to = at;
                    }
                }
                END_LOOP => {
                    let start = (0..i)
                        .rev()
                        .find(|&k| commands[k].code == LOOP && commands[k].indent == c.indent);
                    to.extend(start);
                }
                // Out of the loop it is in, at a lower indent.
                BREAK_LOOP => {
                    let out = (i + 1..end)
                        .find(|&k| commands[k].code == END_LOOP && commands[k].indent < c.indent);
                    to = vec![out.map_or(end, |k| k + 1)];
                }
                END_EVENT_PROCESSING => to = vec![end],
                // Nothing comes after: the next game starts with no picture.
                GAME_OVER | RETURN_TO_TITLE => to = Vec::new(),
                _ => {}
            }
            to
        })
        .collect()
}

impl<'a> Walk<'a> {
    /// `picture` is drawn from here: together with all that is.
    fn show(&mut self, state: &State, picture: &Shown) {
        for (other, up) in &state.up {
            if *up != Up::Hidden && other != picture {
                self.out.pairs.insert(ordered(picture, other));
            }
        }
        self.seen.insert(picture.clone());
        self.drawn.insert(picture.clone());
    }

    /// The commands a `CallEvent` can run from the maps `on`, and the event
    /// they are of: none if it names one that is not there, and `Err` if
    /// variables say which.
    #[allow(clippy::type_complexity)]
    fn called(
        &self,
        p: &[i32],
        this: i32,
        on: &BTreeSet<i32>,
    ) -> Result<Vec<(&'a [Command], i32)>, ()> {
        match p {
            [0, n, ..] => Ok(self
                .commons
                .get(n)
                .map(|c| (c.as_slice(), this))
                .into_iter()
                .collect()),
            [1, event, page, ..] => {
                let id = if *event == THIS_EVENT { this } else { *event };
                let map = |m: &i32| match *m == self.map.id {
                    true => Some(self.map),
                    false => self.maps.get(m).copied(),
                };
                Ok((on.iter().filter_map(map))
                    .filter_map(|m| page_of(m, id, *page))
                    .collect())
            }
            _ => Err(()),
        }
    }

    /// Whether `commands`, or the common events they call, touch a picture,
    /// or can: a call to a map's page is taken for one that does, since which
    /// it is depends on the map.
    fn touches(&mut self, commands: &'a [Command]) -> bool {
        let at = commands.as_ptr() as usize;
        if let Some(&known) = self.touching.get(&at) {
            return known;
        }
        // One that calls itself answers for the rest of it.
        self.touching.insert(at, false);
        let any = commands.iter().any(|c| match c.code {
            SHOW_PICTURE | MOVE_PICTURE | ERASE_PICTURE | TELEPORT | RECALL_TO_LOCATION => true,
            CALL_EVENT => match c.parameters.as_slice() {
                [0, n, ..] => match self.commons.get(n) {
                    Some(body) => self.touches(body),
                    None => false,
                },
                _ => true,
            },
            _ => false,
        });
        self.touching.insert(at, any);
        any
    }

    /// [`Walk::run`] for a body that is called, **a picture at a time**: what
    /// happens to one does not depend on the others that are up, so what it
    /// leaves of them all is what it leaves of each, and a body called from a
    /// hundred places with a hundred states is walked once for each picture
    /// that is up in some. Vampires Dawn's menus, whose common events call each
    /// other all the time, took more than half an hour otherwise.
    fn through(&mut self, body: &'a [Command], whose: i32, state: &State) -> State {
        let none = State {
            up: BTreeMap::new(),
            ..state.clone()
        };
        let mut after = self.run(body, whose, none.clone());
        // With the ones it has brought back so far drawn too: two of them are
        // never in one walk, so nothing else says they are up together.
        let mut state = state.clone();
        for (picture, up) in state.up.clone() {
            let one = State {
                up: BTreeMap::from([(picture.clone(), up)]),
                ..none.clone()
            };
            let before = std::mem::take(&mut self.drawn);
            join(&mut after, &self.run(body, whose, one));
            // One that was up and not drawn, and a move brings back: with all
            // that are, which are not there in its walk.
            if up == Up::Hidden && self.drawn.contains(&picture) {
                self.show(&state, &picture);
                state.up.insert(picture, Up::Seen);
            }
            self.drawn.extend(before);
        }
        after
    }

    /// What `commands`, of event `this`, leave up when they start from
    /// `entry`.
    fn run(&mut self, commands: &'a [Command], this: i32, entry: State) -> State {
        let whose = commands.as_ptr() as usize;
        // One that calls itself has no end to follow.
        if self.calls.contains(&whose) {
            self.out.unknown = true;
            return entry;
        }
        let key = (whose, this, entry);
        if let Some((out, drawn)) = self.done.get(&key) {
            self.drawn.extend(drawn.iter().cloned());
            return out.clone();
        }
        let before = std::mem::take(&mut self.drawn);
        self.calls.push(whose);
        let to = next_of(commands);
        let mut at: Vec<Option<State>> = vec![None; commands.len() + 1];
        at[0] = Some(key.2.clone());
        let mut left = BTreeSet::from([0]);
        while let Some(i) = left.pop_first().filter(|_| !self.out.unknown) {
            if i == commands.len() {
                continue;
            }
            let state = at[i].clone().unwrap_or_default();
            join(&mut self.any, &state);
            let after = self.step(&commands[i], this, state);
            join(&mut self.any, &after);
            for &k in &to[i] {
                let changed = match &mut at[k] {
                    Some(had) => join(had, &after),
                    none => {
                        *none = Some(after.clone());
                        true
                    }
                };
                if changed {
                    left.insert(k);
                }
            }
        }
        self.calls.pop();
        let out = at[commands.len()].take().unwrap_or_default();
        self.done.insert(key, (out.clone(), self.drawn.clone()));
        self.drawn.extend(before);
        out
    }

    /// One command. While the page is surely on another map, its pictures are
    /// not this one's.
    fn step(&mut self, c: &Command, this: i32, mut state: State) -> State {
        let p = &c.parameters;
        let of = |k: usize| p.get(k).copied().unwrap_or(0);
        let here = state.on.contains(&self.map.id);
        match c.code {
            SHOW_PICTURE | MOVE_PICTURE | ERASE_PICTURE if !here => {}
            SHOW_PICTURE => {
                let picture = (of(0), c.string.to_lowercase());
                self.out.known.insert(picture.clone());
                take_down(&mut state, of(0));
                if of(6) < HIDDEN {
                    self.show(&state, &picture);
                    state.up.insert(picture, Up::Seen);
                } else {
                    state.up.insert(picture, Up::Hidden);
                }
            }
            MOVE_PICTURE => {
                let (tenths, waits) = (of(14), of(15) != 0);
                let moved: Vec<(Shown, Up)> = (state.up)
                    .iter()
                    .filter(|((n, _), up)| *n == of(0) && !matches!(up, Up::Gone(_)))
                    .map(|(s, &up)| (s.clone(), up))
                    .collect();
                for (picture, up) in moved {
                    let to = if of(6) < HIDDEN {
                        self.show(&state, &picture);
                        Up::Seen
                    } else {
                        match up {
                            Up::Hidden => Up::Hidden,
                            // At least the frame it takes.
                            _ => Up::Fading(tenths.max(1)),
                        }
                    };
                    state.up.insert(picture, to);
                }
                if waits {
                    wait(&mut state, tenths);
                }
            }
            ERASE_PICTURE => take_down(&mut state, of(0)),
            // The page's own: one it calls is another's, or nobody's.
            ERASE_EVENT if self.calls.len() == 1 => state.erased = here,
            WAIT => wait(&mut state, of(0)),
            TINT_SCREEN if of(5) != 0 => wait(&mut state, of(4)),
            // The player's to end.
            SHOW_MESSAGE | SHOW_CHOICE | INPUT_NUMBER | ENEMY_ENCOUNTER | OPEN_SHOP | SHOW_INN
            | ENTER_HERO_NAME | OPEN_SAVE_MENU => wait(&mut state, 1),
            // A jump erases every picture, but for one to the map it is on. One
            // to a map the cartridge does not carry is a message there.
            TELEPORT if of(0) == self.map.id => state.on = BTreeSet::from([of(0)]),
            TELEPORT if self.maps.contains_key(&of(0)) => {
                state.on = BTreeSet::from([of(0)]);
                state.up.clear();
            }
            // Where it goes only the game knows: here too.
            RECALL_TO_LOCATION => {
                state.on.insert(self.map.id);
            }
            CALL_EVENT => match self.called(p, this, &state.on) {
                Ok(bodies) => {
                    let mut after = State {
                        erased: state.erased,
                        ..State::default()
                    };
                    let mut ran = false;
                    for (body, whose) in bodies {
                        if self.touches(body) {
                            join(&mut after, &self.through(body, whose, &state));
                            ran = true;
                        }
                    }
                    // On another of the maps it may call nobody.
                    if !ran || state.on.len() > 1 {
                        join(&mut after, &state);
                    }
                    state = after;
                }
                Err(()) => self.out.unknown |= here,
            },
            _ => {}
        }
        state
    }
}

/// RM2k's "this event" in a `CallEvent`.
const THIS_EVENT: i32 = 10005;

/// The pictures of `map` —its pages, with the copies of the common events the
/// map carries among its events, and the `cases` that run on it— that can be
/// up together, with what the `visitors` from other maps show there. `commons`
/// are the common events, which the pages call.
pub fn of_map(
    map: &GameMap,
    commons: &BTreeMap<i32, Vec<Command>>,
    cases: &[&[Command]],
    visitors: &Visitors,
) -> Together {
    let mut walk = Walk {
        map,
        maps: &visitors.maps,
        commons,
        out: Together::default(),
        seen: BTreeSet::new(),
        any: State::default(),
        done: BTreeMap::new(),
        drawn: BTreeSet::new(),
        touching: BTreeMap::new(),
        calls: Vec::new(),
    };
    struct Of<'a> {
        commands: &'a [Command],
        event: i32,
        parallel: bool,
        /// The map it starts on.
        on: i32,
    }
    let pages: Vec<Of> = map
        .events
        .iter()
        .flat_map(|e| {
            e.pages.iter().map(move |p| Of {
                commands: p.commands.as_slice(),
                event: e.id,
                parallel: p.trigger == TRIGGER_PARALLEL,
                on: map.id,
            })
        })
        .chain(cases.iter().map(|&commands| Of {
            commands,
            event: 0,
            parallel: false,
            on: map.id,
        }))
        .chain(
            (visitors.pages.get(&map.id).into_iter().flatten()).map(|&(on, event, commands)| Of {
                commands,
                event,
                parallel: false,
                on,
            }),
        )
        .collect();
    let pages: Vec<Of> = pages
        .into_iter()
        .filter(|p| walk.touches(p.commands))
        .collect();
    // What each page finds up: what any foreground one left, but its own event
    // if it was erased, and whatever a parallel one had at any time; and a
    // parallel one, whatever anyone had.
    let mut left: Vec<State> = vec![State::default(); pages.len()];
    let mut beside: Vec<State> = vec![State::default(); pages.len()];
    let mut seen: Vec<BTreeSet<Shown>> = vec![BTreeSet::new(); pages.len()];
    loop {
        let mut changed = false;
        for (k, page) in pages.iter().enumerate() {
            let mut found = State::default();
            if page.on == map.id {
                for (o, other) in pages.iter().enumerate() {
                    let gone = other.event == page.event && other.on == map.id && left[o].erased;
                    if page.parallel || other.parallel {
                        join(&mut found, &beside[o]);
                    } else if !gone {
                        join(&mut found, &left[o]);
                    }
                }
            }
            walk.seen.clear();
            walk.any = State::default();
            walk.done.clear();
            found.on = BTreeSet::from([page.on]);
            found.erased = false;
            let mut leaves = walk.run(page.commands, page.event, found);
            // Something else starts a frame later at the least.
            let settled = |s: &mut State| {
                s.up.retain(|_, up| !matches!(up, Up::Gone(_)));
                s.on.clear();
            };
            settled(&mut leaves);
            let mut any = std::mem::take(&mut walk.any);
            settled(&mut any);
            changed |= join(&mut beside[k], &any);
            let erased = leaves.erased;
            changed |= join(&mut left[k], &leaves);
            left[k].erased = erased;
            seen[k].extend(walk.seen.iter().cloned());
        }
        if !changed || walk.out.unknown {
            break;
        }
    }
    for (k, _) in pages.iter().enumerate().filter(|(_, p)| p.parallel) {
        for (_, theirs) in seen.iter().enumerate().filter(|(o, _)| *o != k) {
            for a in &seen[k] {
                for b in theirs.iter().filter(|b| *b != a) {
                    walk.out.pairs.insert(ordered(a, b));
                }
            }
        }
    }
    walk.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Event, Page};

    fn c(code: i32, indent: i32, string: &str, parameters: &[i32]) -> Command {
        Command {
            code,
            indent,
            string: string.to_string(),
            parameters: parameters.to_vec(),
        }
    }

    fn show(n: i32, name: &str, transparency: i32) -> Command {
        c(
            SHOW_PICTURE,
            0,
            name,
            &[
                n,
                0,
                160,
                120,
                0,
                100,
                transparency,
                1,
                100,
                100,
                100,
                100,
                0,
                0,
            ],
        )
    }

    fn fade(n: i32, transparency: i32, tenths: i32, waits: i32) -> Command {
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
            waits,
        ];
        c(MOVE_PICTURE, 0, "", &p)
    }

    fn erase(n: i32) -> Command {
        c(ERASE_PICTURE, 0, "", &[n])
    }

    fn pause(tenths: i32) -> Command {
        c(WAIT, 0, "", &[tenths])
    }

    fn page(id: i32, trigger: i32, commands: Vec<Command>) -> Page {
        Page {
            id,
            character_name: String::new(),
            dump_name: String::new(),
            character_index: 0,
            direction: 2,
            pattern: 1,
            layer: 0,
            animation_type: 0,
            translucent: false,
            trigger,
            commands,
            switches_off: Vec::new(),
            switches_on: Vec::new(),
        }
    }

    /// A map of an event for each page.
    fn map(pages: Vec<(i32, Vec<Command>)>) -> GameMap {
        GameMap {
            id: 1,
            chipset_id: 1,
            width: 20,
            height: 15,
            scroll_type: 0,
            events: pages
                .into_iter()
                .enumerate()
                .map(|(k, (trigger, commands))| Event {
                    id: k as i32 + 1,
                    x: 0,
                    y: 0,
                    pages: vec![page(1, trigger, commands)],
                })
                .collect(),
            twins: Vec::new(),
        }
    }

    /// Two shown hidden and both brought back by one common event: on the
    /// screen at once, as with the same moves written in the page. Until
    /// 2026-12-24 a called body, walked a picture at a time, paired neither
    /// with the other.
    #[test]
    fn two_hidden_ones_a_call_brings_back_are_together() {
        let moves = vec![fade(1, 0, 5, 0), fade(2, 0, 5, 1)];
        let shown = vec![show(1, "a", 100), show(2, "b", 100)];
        let (a, b) = ((1, "a".to_string()), (2, "b".to_string()));
        let of = |page: Vec<Command>, commons: &BTreeMap<i32, Vec<Command>>| {
            of_map(&map(vec![(0, page)]), commons, &[], &Visitors::default())
        };
        let inline = [shown.clone(), moves.clone(), vec![pause(50)]].concat();
        assert!(of(inline, &BTreeMap::new()).are(&a, &b));
        let call = c(CALL_EVENT, 0, "", &[0, 7, 0]);
        let calling = [shown, vec![call, pause(50)]].concat();
        let commons = BTreeMap::from([(7, moves.clone())]);
        assert!(of(calling.clone(), &commons).are(&a, &b));
        // Two calls deep too.
        let commons = BTreeMap::from([(7, vec![c(CALL_EVENT, 0, "", &[0, 8, 0])]), (8, moves)]);
        assert!(of(calling, &commons).are(&a, &b));
    }

    fn walked(pages: Vec<(i32, Vec<Command>)>) -> Together {
        of_map(&map(pages), &BTreeMap::new(), &[], &Visitors::default())
    }

    fn are(t: &Together, a: (i32, &str), b: (i32, &str)) -> bool {
        t.are(&(a.0, a.1.to_string()), &(b.0, b.1.to_string()))
    }

    /// The cards of a game's credits: each fades out and the next takes its
    /// number, over one that stays up under another, faded out and never
    /// erased.
    #[test]
    fn cards_that_fade_out_before_the_next_are_apart() {
        let t = walked(vec![(
            0,
            vec![
                show(1, "Title", 100),
                fade(1, 10, 20, 0),
                show(2, "Shadow", 100),
                fade(2, 55, 20, 1),
                fade(2, 100, 20, 0),
                fade(1, 100, 20, 1),
                erase(1),
                show(1, "One", 100),
                fade(1, 10, 10, 1),
                fade(1, 100, 10, 1),
                show(1, "Two", 100),
                fade(1, 10, 10, 1),
            ],
        )]);
        assert!(are(&t, (1, "title"), (2, "shadow")));
        assert!(!are(&t, (1, "one"), (2, "shadow")));
        assert!(!are(&t, (1, "one"), (1, "two")));
        assert!(!are(&t, (1, "title"), (1, "one")));
        assert!(are(&t, (1, "one"), (5, "not shown by any command")));
    }

    /// A fade nobody waits for is still up; and a `Wait` as long as it, no.
    #[test]
    fn a_fade_is_up_until_it_has_been_waited_for() {
        let with = |tenths| {
            let t = walked(vec![(
                0,
                vec![
                    show(1, "a", 0),
                    fade(1, 100, 10, 0),
                    pause(tenths),
                    show(2, "b", 0),
                    // A page can run again, and finds what it left.
                    erase(2),
                ],
            )]);
            are(&t, (1, "a"), (2, "b"))
        };
        assert!(with(9));
        assert!(!with(10));
    }

    /// One that takes another's number on the spot would blink; after a
    /// tenth of a second there was nothing anyway.
    #[test]
    fn one_replaced_on_the_spot_is_together_with_the_next() {
        let t = walked(vec![(
            0,
            vec![
                show(1, "a", 0),
                pause(5),
                show(1, "b", 0),
                pause(5),
                erase(1),
                pause(1),
                show(1, "c", 0),
                erase(1),
            ],
        )]);
        assert!(are(&t, (1, "a"), (1, "b")));
        assert!(!are(&t, (1, "b"), (1, "c")));
        assert!(!are(&t, (1, "a"), (1, "c")));
    }

    /// What a page leaves up is there for every other; what it erased, not;
    /// and a parallel one's is there with everything.
    #[test]
    fn what_a_page_leaves_up_meets_the_others() {
        let left = vec![show(1, "left", 0)];
        let erased = vec![show(2, "erased", 0), erase(2)];
        let other = vec![show(3, "other", 0), erase(3)];
        let t = walked(vec![
            (0, left.clone()),
            (0, erased.clone()),
            (0, other.clone()),
        ]);
        assert!(are(&t, (1, "left"), (2, "erased")));
        assert!(are(&t, (1, "left"), (3, "other")));
        assert!(!are(&t, (2, "erased"), (3, "other")));
        let t = walked(vec![(0, left), (TRIGGER_PARALLEL, erased), (0, other)]);
        assert!(are(&t, (2, "erased"), (3, "other")));
    }

    /// A page finds what it left, unless it erased its event.
    #[test]
    fn a_page_runs_again_unless_it_erased_its_event() {
        let with = |last: Command| {
            let commands = vec![show(1, "a", 0), erase(1), pause(1), show(2, "b", 0), last];
            let t = walked(vec![(TRIGGER_AUTOSTART, commands)]);
            are(&t, (1, "a"), (2, "b"))
        };
        assert!(with(pause(1)));
        assert!(!with(c(ERASE_EVENT, 0, "", &[])));
    }

    /// The branches of a condition meet after it, a loop comes back to its
    /// start and a label is where its jump goes.
    #[test]
    fn every_path_counts() {
        let inside = |mut c: Command| {
            c.indent = 1;
            c
        };
        let t = walked(vec![(
            0,
            vec![
                c(COND_BRANCH, 0, "", &[0, 1, 0]),
                inside(show(1, "then", 0)),
                c(COND_ELSE, 0, "", &[]),
                inside(erase(1)),
                inside(pause(1)),
                inside(show(2, "else", 0)),
                c(COND_END, 0, "", &[]),
                show(3, "after", 0),
                erase(1),
                erase(2),
                erase(3),
            ],
        )]);
        assert!(are(&t, (1, "then"), (3, "after")));
        assert!(are(&t, (2, "else"), (3, "after")));
        assert!(!are(&t, (1, "then"), (2, "else")));
        let t = walked(vec![(
            0,
            vec![
                c(LOOP, 0, "", &[]),
                inside(show(1, "first", 0)),
                inside(erase(1)),
                inside(pause(1)),
                inside(show(2, "second", 0)),
                c(END_LOOP, 0, "", &[]),
            ],
        )]);
        assert!(are(&t, (1, "first"), (2, "second")));
        let t = walked(vec![(
            0,
            vec![
                c(LABEL, 0, "", &[4]),
                show(1, "first", 0),
                erase(1),
                pause(1),
                show(2, "second", 0),
                c(JUMP_TO_LABEL, 0, "", &[4]),
            ],
        )]);
        assert!(are(&t, (1, "first"), (2, "second")));
    }

    /// A called body that brings one back finds the others that are up.
    #[test]
    fn a_call_that_brings_one_back_meets_the_others() {
        let commons = BTreeMap::from([(7, vec![fade(1, 0, 5, 1)])]);
        let page = vec![
            show(1, "hidden", 100),
            show(2, "up", 0),
            c(CALL_EVENT, 0, "", &[0, 7, 0]),
            erase(1),
            erase(2),
        ];
        let t = of_map(&map(vec![(0, page)]), &commons, &[], &Visitors::default());
        assert!(are(&t, (1, "hidden"), (2, "up")));
    }

    /// A call is walked where it is; one by variables keeps all together, and
    /// after a jump to another map nothing is this one's.
    #[test]
    fn calls_are_followed_and_what_cannot_be_is_together() {
        let commons = BTreeMap::from([(7, vec![erase(1), pause(1)])]);
        let page = |call: &[i32]| {
            vec![
                show(1, "a", 0),
                c(CALL_EVENT, 0, "", call),
                show(2, "b", 0),
                c(TELEPORT, 0, "", &[2, 0, 0]),
                show(3, "elsewhere", 0),
            ]
        };
        let mut away = map(Vec::new());
        away.id = 2;
        let visitors = Visitors {
            maps: BTreeMap::from([(2, &away)]),
            ..Visitors::default()
        };
        let of = |call: &[i32]| of_map(&map(vec![(0, page(call))]), &commons, &[], &visitors);
        let known = of(&[0, 7, 0]);
        assert!(!are(&known, (1, "a"), (2, "b")));
        assert!(are(&known, (1, "a"), (3, "elsewhere")), "not known here");
        assert!(are(&of(&[2, 7, 1]), (1, "a"), (2, "b")));
    }

    /// A page of another map that jumps here and calls a page of this one: it
    /// is this map's while it is here, and nothing before.
    #[test]
    fn a_visitor_s_pictures_are_here_from_its_jump_on() {
        let here = map(vec![(0, vec![show(2, "called", 0)])]);
        let with = |rest: Vec<Command>| {
            let mut from = map(vec![(TRIGGER_AUTOSTART, rest)]);
            from.id = 9;
            let maps = [&here, &from];
            let commons = BTreeMap::new();
            let visitors = Visitors::of(&maps, &[], &commons);
            of_map(&here, &commons, &[], &visitors)
        };
        let jump = c(TELEPORT, 0, "", &[1, 0, 0]);
        let call = c(CALL_EVENT, 0, "", &[1, 1, 1]);
        let t = with(vec![show(1, "arrives", 0), jump.clone(), call.clone()]);
        assert!(!t.known.contains(&(1, "arrives".to_string())));
        assert!(t.pairs.is_empty());
        let t = with(vec![jump, show(1, "arrives", 0), call]);
        assert!(are(&t, (1, "arrives"), (2, "called")));
        assert!(t.pairs.len() == 1 && !t.unknown);
    }
}
