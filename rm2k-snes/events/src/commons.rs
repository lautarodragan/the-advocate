//! The common events compiled **once**, apart from every map: the automatic
//! ones, the ones the pages call, and every one those call.
//!
//! RM2k runs an automatic common event —trigger 3— whenever its switch is
//! on, on whatever map, exactly like an automatic page of the map. Here its
//! body is compiled a single time, without a map —no events to name, no
//! audio package to note effects in, no pictures but the cartridge's: the big
//! ones and its set of small ones, see [`Setting::pictures`]—, and the ROM
//! looks at its
//! switch each time the foreground interpreter is free: see `common_start`
//! in runtime/common_events.s, and easyrpg's
//! `Game_Map::UpdateForegroundEvents`, which is what it copies.
//!
//! A `CallEvent` inside one of these bodies is **not** pasted in place: it is
//! an `OP_CALL` to the callee's own body, which returns with `OP_RETURN`.
//! That is RM2k's stack of frames, and it is what makes a menu built of calls
//! fit: pasted, common event 39 of the game this was written for, which calls
//! 21, which calls 25 eighteen times, which calls eight others, is more than
//! a hundred thousand commands; shared, each body is there once. A map's
//! page that runs in the foreground calls one too, when the body compiled
//! with the map is the same as without it: see `shares` in
//! [`crate::compile`].
//!
//! **Which bodies there are** is decided before compiling any page —the
//! [`Plan`]—, because the `OP_CALL` carries the callee's index: a body
//! compiles or not on its own —a call to one that does not compile is
//! skipped, as a pasted one is—, so a pass with throwaway registries says
//! which compile, and the ones that are kept are those reachable from an
//! automatic one or a page through bodies that compile. They are compiled
//! for real after every page, in the order of their numbers, with the same
//! registries: what they number goes at the end and moves nobody's index.

use crate::answer::Hex;
use crate::codes::*;
use crate::compile::{
    compile_page, Ctx, DecisionKey, Indices, SoundSettings, COND_ACTOR, COND_ACTOR_EQUIPMENT,
    COND_SWITCH,
};
use crate::fail::{Bad, Result};
use crate::game::{Command, Game};
use crate::landings::Landings;
use crate::losses::{Losses, Origin, PICTURE_MOVE_NOT_DONE, PICTURE_NOT_SHOWN};
use crate::messages::Messages;
use crate::registry::{Pictures, Songs, Troops};
use rm2k_snes_bytecode::events::{OP_DONE, OP_MENU_OPEN, OP_RETURN, OP_SWITCH};
use std::collections::{BTreeMap, BTreeSet};

/// The small pictures of the common events that run without a map, in
/// sets: what can be up at once and goes up to VRAM together.
///
/// A body compiled once names its pictures by an entry of the cartridge's
/// table of them, the same on every map, and the console uploads their
/// tiles beside the map's bank when one is shown: see
/// `registry::CommonPicture`. Only one set is there at a time, so a set
/// is what one common event shows **with every body it calls**: an
/// automatic one and its shared bodies, which run as calls; a parallel one
/// alone, since its calls are pasted. And a shared body that two automatic
/// ones reach is compiled once, with one set, so those two are one set.
/// Only the bodies that show some picture are in a set.
#[derive(Debug, Clone)]
pub struct PictureSet {
    pub parallel: bool,
    /// The common events whose bodies are compiled with it.
    pub commons: Vec<i32>,
    pub pictures: Pictures,
}

/// [`PictureSet`]s of the common events that run anywhere: `gather` is
/// what one body shows, compiled as it will be —`paste` for a parallel
/// one, whose calls are pasted—, or None if it does not compile. Not of
/// those of `never_run`, which nothing can run: a set is its tiles
/// in the cartridge, and A Blurred Line's menu that only an item nobody
/// gives opens was 192 of them.
pub fn picture_sets(
    game: &Game,
    indices: &Indices,
    never_run: &BTreeSet<i32>,
    gather: &mut dyn FnMut(i32, bool) -> Result<Option<Pictures>>,
) -> Result<Vec<PictureSet>> {
    let mut own: BTreeMap<i32, Pictures> = BTreeMap::new();
    let mut groups: Vec<BTreeSet<i32>> = Vec::new();
    for (root, _) in automatic(game, indices) {
        if never_run.contains(&root) {
            continue;
        }
        let mut seen = BTreeSet::new();
        let mut pending = vec![root];
        while let Some(n) = pending.pop() {
            if seen.insert(n) {
                pending.extend(calls_of(game, n));
            }
        }
        let mut showing = BTreeSet::new();
        for n in seen {
            if game.patches.menus.replaced.contains_key(&n) {
                continue;
            }
            if let std::collections::btree_map::Entry::Vacant(e) = own.entry(n) {
                e.insert(gather(n, false)?.unwrap_or_default());
            }
            if !own[&n].table.is_empty() {
                showing.insert(n);
            }
        }
        if showing.is_empty() {
            continue;
        }
        // One with a body of another's: both are one set.
        let (mut merged, rest): (Vec<_>, Vec<_>) =
            groups.into_iter().partition(|g| !g.is_disjoint(&showing));
        let mut group = showing;
        for g in merged.drain(..) {
            group.extend(g);
        }
        groups = rest;
        groups.push(group);
    }
    let union = |numbers: &mut dyn Iterator<Item = &Pictures>| {
        let mut out = Pictures::gathering();
        for p in numbers {
            for (key, _) in &p.table {
                out.gather(key.clone());
            }
            for &t in &p.tinted {
                out.gather_tinted(t);
            }
            for &t in &p.translucent {
                out.gather_translucent(t);
            }
        }
        out
    };
    let mut sets: Vec<PictureSet> = groups
        .into_iter()
        .map(|g| PictureSet {
            parallel: false,
            pictures: union(&mut g.iter().map(|n| &own[n])),
            commons: g.into_iter().collect(),
        })
        .collect();
    sets.sort_by_key(|s| s.commons.first().copied());
    let automatic: BTreeSet<i32> = automatic(game, indices)
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    for n in running_anywhere(game, indices) {
        if automatic.contains(&n) || never_run.contains(&n) {
            continue;
        }
        if let Some(p) = gather(n, true)? {
            if !p.table.is_empty() {
                sets.push(PictureSet {
                    parallel: true,
                    commons: vec![n],
                    pictures: union(&mut std::iter::once(&p)),
                });
            }
        }
    }
    Ok(sets)
}

/// RM2k's trigger of a common event that runs on its own while its switch
/// is on.
const COMMON_AUTOSTART: i32 = TRIGGER_AUTOSTART;
/// How many bodies an `OP_CALL`'s byte can name.
const BODIES_MAX: usize = 256;

/// The shared bodies, in the order of their index.
#[derive(Debug, Clone, Default)]
pub struct Shared {
    /// Each body's common event number and its bytecode.
    pub bodies: Vec<(i32, Vec<u8>)>,
    /// The automatic ones: the switch that turns each on and its body's
    /// index, in the order of their numbers, which is the order RM2k looks
    /// at them in.
    pub autostart: Vec<(i32, u8)>,
    /// The deepest chain of frames, counting the automatic body or the page
    /// that calls as 1: the ROM's call stack has to hold one entry less. None
    /// if the calls make a loop, which only the ROM's cap stops.
    pub depth: Option<usize>,
    /// The common events an automatic one may reach that do not compile,
    /// automatic ones included: for the converter's report.
    pub left_out: Vec<i32>,
    /// The bodies a custom menu runs before a page: each common event's
    /// number and the index of its body without messages —see
    /// [`before_commands`]—, after every other body.
    pub menu_before: Vec<(i32, u8)>,
    /// The effects each automatic one asks for, its own and those of the
    /// bodies it calls, as `(switch, names)`, for the caller to note in the
    /// packages of the maps where it can run, as a parallel one's: see
    /// [`parallel_commons`] and [`turned_on`].
    pub sounds: Vec<(i32, Vec<String>)>,
}

impl Shared {
    pub fn answer(&self) -> crate::answer::Shared {
        crate::answer::Shared {
            bodies: self
                .bodies
                .iter()
                .map(|(n, code)| (*n, Hex(code.clone())))
                .collect(),
            autostart: self.autostart.clone(),
            depth: self.depth,
            left_out: self.left_out.clone(),
            menu_before: self.menu_before.clone(),
        }
    }
}

/// What [`parallel_commons`] answers of each: `(number, switch, pure,
/// code)`.
pub type ParallelCommons = Vec<(i32, i32, bool, Option<Hex>)>;

/// The automatic common events that can run: with a switch and with
/// something to run. One without a switch runs always, from the first
/// frame —RM2k does it—; this compiler does not take those, because a ROM
/// that runs one forever cannot be played, and no game was seen to have one.
pub fn automatic(game: &Game, indices: &Indices) -> Vec<(i32, i32)> {
    game.common_events
        .iter()
        .filter(|(_, c)| c.trigger == COMMON_AUTOSTART && c.switch_flag && !c.commands.is_empty())
        // A switch past the ROM's table: `common_start` would read past
        // `switches`. The table holds every switch the game names —see
        // `indices::switch_top`—, so it guards a mistake, not a game.
        .filter(|(_, c)| indices.holds_switch(c.switch_id as i64))
        .map(|(&n, c)| (n, c.switch_id))
        .collect()
}

/// The common events that run on whatever map without a page of it calling
/// them: the automatic ones and the parallel ones, but those a custom menu
/// replaces, whose body is the menu's opcode. What the pictures they show
/// are gathered from, in the scan —their calls pasted, which is where the
/// pictures of the bodies they call come from—: see
/// `Request::common_pictures`.
pub fn running_anywhere(game: &Game, indices: &Indices) -> Vec<i32> {
    let parallel = game
        .common_events
        .iter()
        .filter(|(_, c)| c.trigger == COMMON_PARALLEL && !c.commands.is_empty())
        .filter(|(_, c)| !c.switch_flag || indices.holds_switch(c.switch_id as i64))
        .map(|(&n, _)| n);
    automatic(game, indices)
        .into_iter()
        .map(|(n, _)| n)
        .chain(parallel)
        .filter(|n| !game.patches.menus.replaced.contains_key(n))
        .collect()
}

/// The common events these commands call by number, which can become an
/// `OP_CALL`. Not the counters: those are their own opcode.
pub fn callees(game: &Game, commands: &[Command]) -> BTreeSet<i32> {
    commands
        .iter()
        .filter(|c| c.code == CALL_EVENT && c.parameters.len() >= 2 && c.parameters[0] == 0)
        .map(|c| c.parameters[1])
        .filter(|n| game.common_events.contains_key(n) && !game.patches.counters.contains_key(n))
        .collect()
}

/// The common events common event `n`'s body calls: none if a custom menu
/// replaces it, since its body is the menu's opcode and not its commands.
fn calls_of(game: &Game, n: i32) -> BTreeSet<i32> {
    if game.patches.menus.replaced.contains_key(&n) {
        return BTreeSet::new();
    }
    callees(game, &game.common_events[&n].commands)
}

/// What a common event a custom menu replaces compiles to, wherever it
/// runs or is called: the menu's opcode, and its switch turned off, which
/// is what the game's own body did when the menu closed —and an automatic
/// common event that does not turn it off runs forever—. Without the
/// `OP_RETURN` or `OP_DONE`, which belong to who carries it.
pub fn menu_open(game: &Game, n: i32) -> Vec<u8> {
    let mut out = vec![OP_MENU_OPEN, game.patches.menus.replaced[&n]];
    let c = &game.common_events[&n];
    if c.switch_flag {
        out.push(OP_SWITCH);
        out.extend((c.switch_id as u16).to_le_bytes());
        out.push(0);
    }
    out
}

/// What a common event a custom menu runs before a page can do: what
/// changes the game's state without waiting. The menu runs it to its end
/// before drawing, inside one frame, so a message would never be read and a
/// wait would never end; the messages and the pictures, which only showed
/// what it counted, are left out —the menu's page shows it instead—, and
/// anything else is refused.
const BEFORE_KEEPS: [i32; 13] = [
    END,
    CONTROL_SWITCHES,
    CONTROL_VARS,
    COND_BRANCH,
    COND_ELSE,
    COND_END,
    LABEL,
    JUMP_TO_LABEL,
    CALL_EVENT,
    COMMENT,
    COMMENT_2,
    LOOP,
    END_LOOP,
];
const BEFORE_DROPS: [i32; 6] = [
    SHOW_MESSAGE,
    SHOW_MESSAGE_2,
    SHOW_PICTURE,
    MOVE_PICTURE,
    ERASE_PICTURE,
    PLAY_SOUND,
];

/// Common event `n`'s commands as a custom menu runs it before a page.
pub fn before_commands(game: &Game, n: i32) -> Result<Vec<Command>> {
    let mut out = Vec::new();
    for c in &game.common_events[&n].commands {
        if BEFORE_DROPS.contains(&c.code) {
            continue;
        }
        if !BEFORE_KEEPS.contains(&c.code) && c.code != BREAK_LOOP {
            return Err(Bad::new(format!(
                "common event {n} runs before a custom menu's page, and command {} is not one the \
                 menu can run inside a frame: only switches, variables, branches, labels, loops and \
                 calls",
                c.code
            )));
        }
        out.push(c.clone());
    }
    Ok(out)
}

/// What a shared body is compiled with besides its registries.
pub struct Setting<'a> {
    pub game: &'a Game,
    pub indices: &'a Indices,
    pub sound: &'a SoundSettings,
    pub map_index: &'a dyn Fn(i64) -> Option<usize>,
    /// The big pictures the bodies can show: the cartridge carries each
    /// once, and the console shows it the same on any map, so a body
    /// without a map shows them as a page does —Book of Three's map item,
    /// common event 23, shows its 640x480 `bo3map` wherever it is used—.
    ///
    /// And the small ones of the cartridge's common table, each with its
    /// set: a body is compiled with those of its own, `sets`, and the
    /// console shows them where the set fits beside the map's bank. See
    /// [`picture_sets`].
    pub pictures: &'a Pictures,
    pub sets: &'a BTreeMap<(bool, i32), usize>,
    /// The graphics the cartridge's pages give after jumping to each map: a
    /// body that jumps runs there, and numbers a route's graphic in that
    /// map's table. See [`crate::landings`].
    pub landings: Option<&'a Landings>,
}

/// One body, with whatever registries it is given.
fn body(
    s: &Setting,
    number: i32,
    commons: &BTreeMap<i32, u8>,
    messages: &mut Messages,
    songs: &mut Songs,
    troops: &mut Troops,
    losses: &mut Losses,
) -> Result<Option<Vec<u8>>> {
    body_of(s, number, commons, messages, songs, troops, false, losses)
}

/// [`body`], or with `before` the one a custom menu runs before a page.
/// What it loses goes to `losses`, under the common event.
#[allow(clippy::too_many_arguments)]
fn body_of(
    s: &Setting,
    number: i32,
    commons: &BTreeMap<i32, u8>,
    messages: &mut Messages,
    songs: &mut Songs,
    troops: &mut Troops,
    before: bool,
    losses: &mut Losses,
) -> Result<Option<Vec<u8>>> {
    if !before && s.game.patches.menus.replaced.contains_key(&number) {
        let mut code = menu_open(s.game, number);
        code.push(OP_RETURN);
        return Ok(Some(code));
    }
    let stripped;
    let commands: &[Command] = if before {
        stripped = before_commands(s.game, number)?;
        &stripped
    } else {
        &s.game.common_events[&number].commands
    };
    let mut pictures = s
        .pictures
        .of_set(s.sets.get(&(false, number)).copied(), commands)
        .of_common(number);
    let mut ctx = Ctx {
        game: s.game,
        indices: s.indices,
        sound: s.sound,
        map_index: s.map_index,
        messages: Some(messages),
        songs: Some(songs),
        graphics: None,
        pictures: Some(&mut pictures),
        troops: Some(troops),
        commons: Some(commons),
        shared: None,
        losses: std::mem::take(losses),
        face: None,
        landings: s.landings,
        jump: None,
        decision_key: DecisionKey::No,
    };
    ctx.losses.enter(Origin::Common(number));
    let code = compile_page(&mut ctx, commands, None, 0, 0);
    ctx.losses.leave();
    *losses = ctx.losses;
    code
}

/// Which bodies there are and their indices, decided before compiling any
/// page.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    /// Each kept body's common event number and its index.
    pub index: BTreeMap<i32, u8>,
    /// The bodies the custom menus run before a page, after the kept ones.
    pub before: BTreeMap<i32, u8>,
    /// The bodies that show and move every picture they name, with the
    /// cartridge's own: see [`Pictures::in_bodies`].
    pub whole_pictures: BTreeSet<i32>,
    roots: Vec<(i32, i32)>,
    from_pages: BTreeSet<i32>,
    left_out: Vec<i32>,
}

/// The plan: which of the common events an automatic one or a page may
/// reach compile as a shared body. `from_pages` are the ones the pages that
/// may call call by number: see `shared` in [`Ctx`].
///
/// Each one is compiled on its own, with throwaway registries and every
/// candidate given an index —a call compiles the same whether its callee
/// does or not—, and the ones kept are those reachable through bodies that
/// compile, and, from a page, through the others too: a body that needs the
/// page's map is pasted into it, and what it calls can still be a call
/// there. The Longing Ribbon's battle, common event 6, places events of its
/// map, and calls common event 4, the game's tables, seventeen times: until
/// 2026-12-18 that one was not kept, it was pasted until the page reached
/// its 64 KB, and the rest of its calls were skipped.
pub fn plan(
    s: &Setting,
    from_pages: BTreeSet<i32>,
    messages: &Messages,
    songs: &Songs,
) -> Result<Plan> {
    let roots = automatic(s.game, s.indices);
    let reach = |starts: Vec<i32>, only: Option<&BTreeSet<i32>>| {
        let keep = |n: &i32| only.is_none_or(|o| o.contains(n));
        let mut seen: BTreeSet<i32> = BTreeSet::new();
        let mut pending: Vec<i32> = starts.into_iter().filter(keep).collect();
        while let Some(n) = pending.pop() {
            if seen.insert(n) {
                pending.extend(calls_of(s.game, n).into_iter().filter(keep));
            }
        }
        seen
    };
    // And what the menus' bodies call: those bodies are compiled apart,
    // without their messages, but what they call is a body like any other.
    let mut before_calls = BTreeSet::new();
    for &n in &s.game.patches.menus.before {
        if !s.game.common_events.contains_key(&n) {
            return Err(Bad::new(format!(
                "a custom menu runs common event {n}, and there is none"
            )));
        }
        before_calls.extend(callees(s.game, &before_commands(s.game, n)?));
    }
    let starts: Vec<i32> = roots
        .iter()
        .map(|&(n, _)| n)
        .chain(from_pages.iter().copied())
        .chain(before_calls)
        .collect();
    let reached = reach(starts.clone(), None);
    let every: BTreeMap<i32, u8> = reached.iter().map(|&n| (n, 0)).collect();
    let mut compiles = BTreeSet::new();
    let mut whole_pictures = BTreeSet::new();
    for &n in &reached {
        let mut m = Messages::measuring(messages.step, messages.window);
        let mut so = songs.clone();
        let mut t = Troops::default();
        let mut lost = Losses::default();
        if body(s, n, &every, &mut m, &mut so, &mut t, &mut lost)?.is_some() {
            compiles.insert(n);
            let picture = [PICTURE_NOT_SHOWN, PICTURE_MOVE_NOT_DONE];
            if !lost.found.iter().any(|l| picture.contains(&l.kind)) {
                whole_pictures.insert(n);
            }
        }
    }
    let mut kept = reach(starts, Some(&compiles));
    let pasted = reach(from_pages.iter().copied().collect(), None);
    kept.extend(pasted.intersection(&compiles));
    if kept.len() + s.game.patches.menus.before.len() > BODIES_MAX {
        return Err(Bad::new(format!(
            "{} shared common event bodies, and OP_CALL names {BODIES_MAX}",
            kept.len()
        )));
    }
    let from_automatic = reach(roots.iter().map(|&(n, _)| n).collect(), None);
    Ok(Plan {
        index: kept
            .iter()
            .enumerate()
            .map(|(i, &n)| (n, i as u8))
            .collect(),
        before: s
            .game
            .patches
            .menus
            .before
            .iter()
            .enumerate()
            .map(|(k, &n)| (n, (kept.len() + k) as u8))
            .collect(),
        whole_pictures,
        roots,
        from_pages,
        left_out: from_automatic.difference(&compiles).copied().collect(),
    })
}

/// The shared bodies, compiled with the cartridge's registries after every
/// page. Songs and effects are numbered but noted in no package
/// —`songs.current` is None—: a page that calls one noted its effects in
/// its map's package when it chose to call it. An automatic one's, and
/// those of the bodies it calls, come back in [`Shared::sounds`], for the
/// packages of the maps where its switch can be on: until 2026-12-15 they
/// played only where the map's package already carried them, and Desert
/// Nightmare's menus, `Menü 1 aktiv` to `Menü 3 aktiv`, moved their cursor
/// in silence on a map whose pages play no `Beep_3`.
pub fn compile(
    s: &Setting,
    plan: &Plan,
    messages: &mut Messages,
    songs: &mut Songs,
    troops: &mut Troops,
    losses: &mut Losses,
) -> Result<Shared> {
    let mut shared = Shared::default();
    let mut asked: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for &n in plan.index.keys() {
        songs.loose = Some(Vec::new());
        let code = body(s, n, &plan.index, messages, songs, troops, losses)?;
        asked.insert(n, songs.loose.take().unwrap_or_default());
        let Some(code) = code else {
            return Err(Bad::new(format!(
                "common event {n} compiled on its own and not with the cartridge's registries"
            )));
        };
        shared.bodies.push((n, code));
    }
    for &(root, switch) in &plan.roots {
        if !plan.index.contains_key(&root) {
            continue;
        }
        let mut names: Vec<String> = Vec::new();
        let mut seen = BTreeSet::new();
        let mut pending = vec![root];
        while let Some(n) = pending.pop() {
            if !plan.index.contains_key(&n) || !seen.insert(n) {
                continue;
            }
            for name in asked.get(&n).into_iter().flatten() {
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
            pending.extend(calls_of(s.game, n));
        }
        if !names.is_empty() {
            shared.sounds.push((switch, names));
        }
    }
    shared.autostart = plan
        .roots
        .iter()
        .filter_map(|&(n, switch)| plan.index.get(&n).map(|&i| (switch, i)))
        .collect();
    for (&n, &index) in &plan.before {
        let Some(code) = body_of(s, n, &plan.index, messages, songs, troops, true, losses)? else {
            return Err(Bad::new(format!(
                "common event {n}, which a custom menu runs before a page, does not compile"
            )));
        };
        debug_assert_eq!(index as usize, shared.bodies.len());
        shared.bodies.push((n, code));
        shared.menu_before.push((n, index));
    }
    shared.depth = depth(s.game, plan);
    shared.left_out = plan.left_out.clone();
    Ok(shared)
}

/// The longest chain of frames: from an automatic body, or from a page that
/// calls one —which counts one more—, through the kept bodies; None if they
/// loop. A page that may call is counted whether it ends up calling or
/// pasting: it is a bound. And a body pasted into a page that calls a kept
/// one is that page calling it, so every kept body that is not automatic
/// counts as a page's.
fn depth(game: &Game, plan: &Plan) -> Option<usize> {
    fn walk(
        game: &Game,
        kept: &BTreeMap<i32, u8>,
        n: i32,
        open: &mut BTreeSet<i32>,
        memo: &mut BTreeMap<i32, usize>,
    ) -> Option<usize> {
        if let Some(&d) = memo.get(&n) {
            return Some(d);
        }
        if !open.insert(n) {
            return None;
        }
        let mut deepest = 0;
        for c in calls_of(game, n) {
            if kept.contains_key(&c) {
                deepest = deepest.max(walk(game, kept, c, open, memo)?);
            }
        }
        open.remove(&n);
        memo.insert(n, deepest + 1);
        Some(deepest + 1)
    }
    let mut memo = BTreeMap::new();
    let mut deepest = 0;
    let automatic: BTreeSet<i32> = plan.roots.iter().map(|&(n, _)| n).collect();
    let starts = plan
        .roots
        .iter()
        .map(|&(n, _)| (n, 0))
        .chain(plan.from_pages.iter().map(|&n| (n, 1)))
        .chain(
            plan.index
                .keys()
                .filter(|n| !automatic.contains(n))
                .map(|&n| (n, 1)),
        );
    for (n, extra) in starts {
        if plan.index.contains_key(&n) {
            deepest =
                deepest.max(extra + walk(game, &plan.index, n, &mut BTreeSet::new(), &mut memo)?);
        }
    }
    Some(deepest)
}

/// What a **pure** parallel common event may have: branches on a switch or
/// on what an actor has equipped, and the commands that only set a state
/// —its skills, the three permissions—, with their block ends and comments.
const PURE_KEEPS: [i32; 10] = [
    COND_BRANCH,
    COND_ELSE,
    COND_END,
    END,
    CHANGE_SKILLS,
    CHANGE_SAVE_ACCESS,
    CHANGE_MENU_ACCESS,
    CHANGE_ESCAPE_ACCESS,
    COMMENT,
    COMMENT_2,
];

/// Whether a parallel common event is pure: it only reads switches and the
/// equipment, and only writes skills and permissions. One of those gives the
/// same result on every frame until what it reads changes, or until
/// something else writes what it writes —a page's `ChangeSaveAccess`
/// against the game's `EnableSaving`—, and it never waits, so the ROM runs
/// it only on the frame after one of those: see `compar_tick` in
/// runtime/common_events.s. In the game this was written for they are
/// three: 2 `DisableSaving`, 8 `EnableSaving` and 37 `UpdateAG7 Skills`,
/// whose body every frame was measured on 2026-09-27 at about an eighth of
/// the frame's CPU.
///
/// What is left out: an actor that learns, by levelling up, a skill a pure
/// one takes away keeps it until the next run.
pub fn pure(commands: &[Command]) -> bool {
    commands.iter().all(|c| {
        PURE_KEEPS.contains(&c.code)
            && (c.code != COND_BRANCH
                || c.p(0) == Some(COND_SWITCH)
                || (c.p(0) == Some(COND_ACTOR) && c.p(2) == Some(COND_ACTOR_EQUIPMENT)))
    })
}

/// Whether a map's parallel page is pure, as [`pure`] says of a common
/// event, and it may also change the panorama: `ChangePBG` sets the same
/// state every time it runs, like a permission. The ROM runs one of those
/// only on the frame after what it reads changes —a switch, the equipment,
/// the panorama set by someone else— or after a refresh, which is when it
/// may have become the active page: see `parallel_tick` in
/// runtime/event_pages.s. The Frozen World's `BackdropSetter`, on its
/// battle screen, is 113 `if switch → ChangePBG`, and running it every
/// frame cost the screen ~110 of the frame's 262 lines.
pub fn pure_page(commands: &[Command]) -> bool {
    commands
        .iter()
        .all(|c| c.code == CHANGE_PBG || pure(std::slice::from_ref(c)))
}

/// The parallel common events —trigger 4, with commands—, each compiled
/// once and without a map, as `[number, switch, pure, code]`: the switch
/// that turns it on, 0 if it has none and runs always; whether it is
/// [`pure`]; and its bytecode, or null if it does not compile.
///
/// RM2k gives each one **its own interpreter**, which runs every frame while
/// the switch is on, before the map's parallel pages: easyrpg's
/// `Game_Map::UpdateCommonEvents` and `Game_CommonEvent::Update`. The ROM
/// does the same —see `compar_tick` in runtime/common_events.s—, so these
/// bodies are pages that end in `OP_DONE` and start over on the next frame,
/// like a map's parallel page.
///
/// A `CallEvent` in them is **pasted**, as in a map's parallel page: the
/// ROM has one call stack, the foreground's, and a parallel that waits in
/// the middle of a call would hold it across frames. Songs and effects are
/// numbered but noted in no package, as in the shared bodies; the effects
/// each one asks for come back apart, as `(switch, names)`, for the caller
/// to note in the packages of the maps where it can run: see
/// [`turned_on`].
pub fn parallel_commons(
    s: &Setting,
    messages: &mut Messages,
    songs: &mut Songs,
    troops: &mut Troops,
    losses: &mut Losses,
) -> Result<(ParallelCommons, Vec<(i32, Vec<String>)>)> {
    let mut out = Vec::new();
    let mut sounds = Vec::new();
    let associations = s.landings.map(Landings::associations_only);
    for (&number, c) in &s.game.common_events {
        if c.trigger != COMMON_PARALLEL || c.commands.is_empty() {
            continue;
        }
        let code = if c.switch_flag && !s.indices.holds_switch(c.switch_id as i64) {
            // A switch past the ROM's table: the ROM would read it out of
            // bounds.
            None
        } else if s.game.patches.menus.replaced.contains_key(&number) {
            let mut code = menu_open(s.game, number);
            code.push(OP_DONE);
            Some(code)
        } else {
            let set = s.sets.get(&(true, number)).copied();
            let mut pictures = s.pictures.of_set(set, &c.commands).of_common(number);
            songs.loose = Some(Vec::new());
            let mut ctx = Ctx {
                game: s.game,
                indices: s.indices,
                sound: s.sound,
                map_index: s.map_index,
                messages: Some(&mut *messages),
                songs: Some(&mut *songs),
                graphics: None,
                pictures: Some(&mut pictures),
                troops: Some(&mut *troops),
                commons: None,
                shared: None,
                losses: std::mem::take(losses),
                face: None,
                // A parallel body goes on in the same frame on the map it
                // was on, as a parallel page: no landings, and a graphic
                // after its jump is dropped as before. But not the
                // associations, which every map's table has at the same
                // index: Vampires Dawn's wolf and bat give the hero one.
                landings: associations.as_ref(),
                jump: None,
                decision_key: DecisionKey::No,
            };
            ctx.losses.enter(Origin::Common(number));
            let code = compile_page(&mut ctx, &c.commands, None, 0, 0);
            ctx.losses.leave();
            *losses = std::mem::take(&mut ctx.losses);
            let asked = songs.loose.take().unwrap_or_default();
            let code = code?;
            if code.is_some() && !asked.is_empty() {
                sounds.push((if c.switch_flag { c.switch_id } else { 0 }, asked));
            }
            code
        };
        let switch = if c.switch_flag { c.switch_id } else { 0 };
        out.push((number, switch, pure(&c.commands), code.map(Hex)));
    }
    Ok((out, sounds))
}

/// `ControlSwitches`' operation that turns them off: the others turn them
/// on or flip them.
const SWITCH_OFF: i32 = 1;

/// The commands that take no frame and leave the map where it is: between a
/// `ControlSwitches` and a `Teleport` they keep the switch from being seen
/// on this map. See [`TurnedOn`].
const INSTANT: [i32; 10] = [
    CONTROL_SWITCHES,
    CONTROL_VARS,
    TIMER_OPERATION,
    CHANGE_GOLD,
    CHANGE_ITEMS,
    CHANGE_PARTY_MEMBERS,
    WEATHER_EFFECTS,
    COMMENT,
    COMMENT_2,
    END,
];

/// Which of the wanted switches some commands can turn on: `here`, on the
/// map they run on, and `at`, by map number, the ones turned on right
/// before a `Teleport` there.
///
/// It is where a parallel common event's effects go in a package: the
/// maps whose pages can turn its switch on, and every map if the database,
/// or a parallel or automatic common event, can. A map the party only
/// reaches with the switch already on, and that does not turn it on itself,
/// does not carry them, and there the effects stay silent: carrying them in
/// every map instead costs each package their ARAM, and A Blurred Line's
/// `Raining`'s `Rain1` alone is five seconds of it. The same rule copies the
/// automatic ones with pictures into the maps: `common_pages.rs` in the
/// converter.
///
/// **A switch turned on right before a `Teleport` counts for the
/// destination**, with only [`INSTANT`] commands in between: RM2k moves the
/// party in the same frame —easyrpg's `Scene_Map::UpdateStage2` starts the
/// pending teleport after the map's update, and the parallel common events
/// went first in it—, so the common event never runs on the map that turned
/// its switch on. That is ABL's map 21, which turns on 94 and sends the
/// party to map 20 in the rain: counted on 21, `Rain1` took its song's
/// guitar, trumpet and organ down to ~9 kHz, for a rain that never sounds
/// there.
#[derive(Debug, Default, PartialEq)]
pub struct TurnedOn {
    pub here: BTreeSet<i32>,
    pub at: BTreeMap<i32, BTreeSet<i32>>,
}

/// [`TurnedOn`] for `lists` —each a page's commands, or a common event's—
/// and the common events they call, followed down: a `ControlSwitches` that
/// turns a switch on or flips it, or that picks it by a variable.
pub fn turned_on<'a>(
    game: &Game,
    lists: impl IntoIterator<Item = &'a [Command]>,
    wanted: &BTreeSet<i32>,
) -> TurnedOn {
    let mut out = TurnedOn::default();
    let mut seen = BTreeSet::new();
    let mut stack: Vec<&[Command]> = lists.into_iter().collect();
    while let Some(list) = stack.pop() {
        for (i, c) in list.iter().enumerate() {
            let p = &c.parameters;
            if c.code == CONTROL_SWITCHES && p.len() >= 4 && p[3] != SWITCH_OFF {
                let on: Vec<i32> = match p[0] {
                    0 => wanted.iter().filter(|&&s| s == p[1]).copied().collect(),
                    1 => wanted
                        .iter()
                        .filter(|&&s| p[1] <= s && s <= p[2])
                        .copied()
                        .collect(),
                    _ => wanted.iter().copied().collect(),
                };
                let teleport = list[i + 1..]
                    .iter()
                    .find(|n| !INSTANT.contains(&n.code))
                    .filter(|n| n.code == TELEPORT && n.indent == c.indent)
                    .and_then(|n| n.parameters.first());
                match teleport {
                    Some(&map) => out.at.entry(map).or_default().extend(on),
                    None => out.here.extend(on),
                }
            }
            if c.code == CALL_EVENT && p.len() >= 2 && p[0] == 0 && seen.insert(p[1]) {
                if let Some(callee) = game.common_events.get(&p[1]) {
                    stack.push(&callee.commands);
                }
            }
        }
    }
    out
}

/// Which of `wanted` can be turned on on any map: by the database —a switch
/// item or skill— or by a parallel or automatic common event, which run
/// wherever the party is, before a `Teleport` or not. See [`turned_on`].
pub fn turned_on_anywhere(game: &Game, wanted: &BTreeSet<i32>) -> BTreeSet<i32> {
    let mut on: BTreeSet<i32> = wanted
        .intersection(&game.database_switches)
        .copied()
        .collect();
    let global = game
        .common_events
        .values()
        .filter(|c| c.trigger == COMMON_PARALLEL || c.trigger == COMMON_AUTOSTART)
        .map(|c| c.commands.as_slice());
    let turned = turned_on(game, global, wanted);
    on.extend(turned.here);
    on.extend(turned.at.into_values().flatten());
    on
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::CommonEvent;
    use crate::registry::Package;

    fn c(code: i32, indent: i32, parameters: Vec<i32>) -> Command {
        Command::new(code, indent, "", parameters)
    }

    /// The Frozen World's `BackdropSetter`, two of its 113 branches: a
    /// switch, and the panorama it asks for.
    fn backdrop_setter() -> Vec<Command> {
        let mut page = Vec::new();
        for switch in [700, 701] {
            page.push(c(
                COND_BRANCH,
                0,
                vec![COND_SWITCH as i32, switch, 0, 0, 0, 0],
            ));
            page.push(c(CHANGE_PBG, 1, vec![0, 0, 0, 0, 0, 0, 0]));
            page.push(c(END, 1, vec![]));
            page.push(c(COND_END, 0, vec![]));
        }
        page.push(c(END, 0, vec![]));
        page
    }

    fn common(trigger: i32, switch: Option<i32>, commands: Vec<Command>) -> CommonEvent {
        CommonEvent {
            trigger,
            switch_flag: switch.is_some(),
            switch_id: switch.unwrap_or(1),
            commands,
        }
    }

    fn on(switch: i32) -> Command {
        c(CONTROL_SWITCHES, 0, vec![0, switch, switch, 0])
    }

    /// What a page pastes can still call: common event 6 places an event of
    /// its map, so it has no shared body, and 4, which it calls, is kept all
    /// the same, and counts in the stack. A body only an automatic event
    /// that does not compile calls is not: nothing would call it.
    #[test]
    fn a_body_called_by_one_that_is_pasted_is_kept() {
        use crate::messages::{Messages, Window};
        let mut game = Game::default();
        let call = |n: i32| c(CALL_EVENT, 0, vec![0, n, 0]);
        let place = c(CHANGE_EVENT_LOCATION, 0, vec![22, 0, 15, 5]);
        game.common_events
            .insert(6, common(5, None, vec![place.clone(), call(4)]));
        game.common_events.insert(4, common(5, None, vec![on(7)]));
        game.common_events
            .insert(8, common(COMMON_AUTOSTART, Some(12), vec![place, call(9)]));
        game.common_events.insert(9, common(5, None, vec![on(8)]));
        let (indices, sound) = (Indices::default(), SoundSettings::default());
        let setting = Setting {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            pictures: &Pictures::default(),
            sets: &BTreeMap::new(),
            landings: None,
        };
        let messages = Messages::new(1, Window::columns(39, 4));
        let plan = plan(&setting, BTreeSet::from([6]), &messages, &Songs::default()).unwrap();
        assert_eq!(plan.index, BTreeMap::from([(4, 0)]));
        assert_eq!(plan.left_out, [8]);
        assert_eq!(depth(&game, &plan), Some(2));
    }

    /// A Blurred Line's `Raining`, common event 3: parallel on switch 94,
    /// `Rain1` and a three-second wait. Its effect comes back apart with
    /// the switch, and is noted in no package: until 2026-10-20 it was
    /// noted nowhere at all, and on map 20 the rain was silent.
    #[test]
    fn a_parallel_common_event_gives_back_its_effects_with_its_switch() {
        use crate::messages::{Messages, Window};
        let mut game = Game::default();
        let rain = Command::new(PLAY_SOUND, 0, "Rain1", vec![70, 100, 50]);
        game.common_events.insert(
            3,
            common(COMMON_PARALLEL, Some(94), vec![rain, c(WAIT, 0, vec![30])]),
        );
        let (indices, sound) = (Indices::default(), SoundSettings::default());
        let setting = Setting {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            pictures: &Pictures::default(),
            sets: &BTreeMap::new(),
            landings: None,
        };
        let mut songs = Songs::default();
        let (bodies, sounds) = parallel_commons(
            &setting,
            &mut Messages::new(1, Window::columns(39, 4)),
            &mut songs,
            &mut Troops::default(),
            &mut Losses::default(),
        )
        .unwrap();
        assert_eq!(bodies.len(), 1);
        assert_eq!(sounds, [(94, vec!["Rain1".to_string()])]);
        assert!(songs.per_package.is_empty());
        assert!(songs.loose.is_none());
    }

    /// An automatic common event's effects, and those of the bodies it
    /// calls, come back with its switch, as a parallel one's: Desert
    /// Nightmare's `Menü 1 aktiv`, on its switch, beeps its cursor and
    /// calls a body that plays `Button`. Until 2026-12-15 they went into
    /// no package.
    #[test]
    fn an_automatic_common_event_gives_back_its_effects_and_its_callees() {
        use crate::messages::{Messages, Window};
        let mut game = Game::default();
        let beep = Command::new(PLAY_SOUND, 0, "Beep_3", vec![100, 100, 50]);
        let button = Command::new(PLAY_SOUND, 0, "Button", vec![100, 100, 50]);
        game.common_events.insert(
            6,
            common(
                COMMON_AUTOSTART,
                Some(12),
                vec![beep, c(CALL_EVENT, 0, vec![0, 7, 0])],
            ),
        );
        game.common_events.insert(7, common(5, None, vec![button]));
        let (indices, sound) = (Indices::default(), SoundSettings::default());
        let setting = Setting {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            pictures: &Pictures::default(),
            sets: &BTreeMap::new(),
            landings: None,
        };
        let messages = Messages::new(1, Window::columns(39, 4));
        let mut songs = Songs::default();
        let plan = plan(&setting, BTreeSet::new(), &messages, &songs).unwrap();
        let shared = compile(
            &setting,
            &plan,
            &mut messages.clone(),
            &mut songs,
            &mut Troops::default(),
            &mut Losses::default(),
        )
        .unwrap();
        assert_eq!(shared.bodies.len(), 2);
        assert_eq!(
            shared.sounds,
            [(12, vec!["Beep_3".to_string(), "Button".to_string()])]
        );
        assert!(songs.per_package.is_empty());
        assert!(songs.loose.is_none());
    }

    /// Vampires Dawn's wolf, common event 18, cut down: parallel on switch
    /// 43, it gives Asgar, actor 2, the wolf, waits until switch 31 —the
    /// Retransform skill's— is on, gives him back his own and turns its
    /// switch off. Until 2026-12-07 a body without a map had no table to
    /// number the graphic in and did not compile, so switch 43 stayed on
    /// with nobody to turn it off: the wolf had no way back.
    #[test]
    fn a_parallel_common_event_gives_an_actor_a_graphic_and_takes_it_back() {
        use crate::messages::{Messages, Window};
        use rm2k_snes_bytecode::events::OP_ACTOR_SPRITE;
        let give = |charset: &str, index: i32| {
            Command::new(CHANGE_SPRITE_ASSOCIATION, 0, charset, vec![2, index, 0])
        };
        let mut game = Game::default();
        let body = vec![
            give("rs3monst", 3),
            c(LOOP, 0, vec![]),
            c(WAIT, 1, vec![10]),
            c(COND_BRANCH, 1, vec![COND_SWITCH as i32, 31, 0, 0, 0, 0]),
            c(BREAK_LOOP, 2, vec![]),
            c(END, 2, vec![]),
            c(COND_END, 1, vec![]),
            c(END, 1, vec![]),
            c(END_LOOP, 0, vec![]),
            give("modified2", 2),
            c(CONTROL_SWITCHES, 0, vec![0, 43, 43, 1]),
        ];
        game.common_events
            .insert(18, common(COMMON_PARALLEL, Some(43), body));
        let associations = crate::indices::associations(&[], &game.common_events, &[]);
        let landings = Landings::gather(
            &[],
            &game.common_events,
            &associations,
            &BTreeSet::new(),
            |_| false,
        );
        let indices = Indices {
            switch_top: 43,
            ..Indices::default()
        };
        let sound = SoundSettings::default();
        let setting = Setting {
            game: &game,
            indices: &indices,
            sound: &sound,
            map_index: &|_| None,
            pictures: &Pictures::default(),
            sets: &BTreeMap::new(),
            landings: Some(&landings),
        };
        let (bodies, _) = parallel_commons(
            &setting,
            &mut Messages::new(1, Window::columns(39, 4)),
            &mut Songs::default(),
            &mut Troops::default(),
            &mut Losses::default(),
        )
        .unwrap();
        let code = bodies[0].3.as_ref().expect("the wolf does not compile");
        let given = |graphic: u8| {
            code.0
                .windows(3)
                .any(|w| w == [OP_ACTOR_SPRITE, 2, graphic])
        };
        assert!(given(0), "Asgar is not given the wolf, slot 0");
        assert!(given(1), "Asgar is not given his own back, slot 1");
    }

    /// Where its effects go: the maps that can turn its switch on, by
    /// themselves or through a common event they call, and every map if a
    /// switch item or skill, or a parallel or automatic common event, can.
    /// Turning it off is not turning it on.
    #[test]
    fn a_switch_is_turned_on_by_a_map_by_a_call_or_anywhere() {
        let mut game = Game::default();
        game.common_events.insert(7, common(5, None, vec![on(95)]));
        game.common_events
            .insert(8, common(COMMON_AUTOSTART, Some(1), vec![on(96)]));
        game.database_switches.insert(97);
        let wanted: BTreeSet<i32> = [94, 95, 96, 97].into_iter().collect();
        let page = [
            on(94),
            c(CONTROL_SWITCHES, 0, vec![0, 96, 96, SWITCH_OFF]),
            c(CALL_EVENT, 0, vec![0, 7, 0]),
        ];
        let set = |v: &[i32]| v.iter().copied().collect::<BTreeSet<i32>>();
        let here = |list: &[Command]| turned_on(&game, [list], &wanted).here;
        assert_eq!(here(&page), set(&[94, 95]));
        assert_eq!(turned_on_anywhere(&game, &wanted), set(&[96, 97]));
        // A range, and one picked by a variable, which may be any.
        assert_eq!(
            here(&[c(CONTROL_SWITCHES, 0, vec![1, 90, 94, 2])]),
            set(&[94])
        );
        assert_eq!(here(&[c(CONTROL_SWITCHES, 0, vec![2, 5, 5, 0])]), wanted);
    }

    /// ABL's map 21: switch 94 on, the rain's weather, another switch off,
    /// and a `Teleport` to map 20 —the party leaves in the same frame—. It
    /// counts for 20 and not for 21. With a wait in between, or the
    /// `Teleport` inside a branch, it counts for the map itself.
    #[test]
    fn a_switch_turned_on_right_before_a_teleport_counts_for_the_destination() {
        let game = Game::default();
        let wanted: BTreeSet<i32> = [94].into_iter().collect();
        let teleport = c(TELEPORT, 0, vec![20, 48, 38]);
        let page = [
            on(94),
            c(WEATHER_EFFECTS, 0, vec![1, 2]),
            c(CONTROL_SWITCHES, 0, vec![0, 115, 115, SWITCH_OFF]),
            teleport.clone(),
        ];
        let turned = turned_on(&game, [&page[..]], &wanted);
        assert!(turned.here.is_empty());
        assert_eq!(turned.at, [(20, wanted.clone())].into_iter().collect());
        let waits = [on(94), c(WAIT, 0, vec![10]), teleport.clone()];
        assert_eq!(turned_on(&game, [&waits[..]], &wanted).here, wanted);
        let nested = [on(94), c(TELEPORT, 1, vec![20, 48, 38])];
        assert_eq!(turned_on(&game, [&nested[..]], &wanted).here, wanted);
    }

    /// And noted last in a package, after what the map's pages asked for,
    /// once.
    #[test]
    fn the_noted_effects_go_after_the_maps_own() {
        let mut songs = Songs {
            current: Some(Package::Map(2)),
            ..Default::default()
        };
        songs.sound(("Thunder9".into(), 100, 80, 50), true);
        songs.sound(("Rain1".into(), 70, 100, 50), true);
        songs.current = None;
        songs.note_sounds(Package::Map(2), &["Rain1".into(), "Rain2".into()]);
        songs.note_sounds(Package::Map(0), &["Rain1".into()]);
        let sounds: Vec<(Package, Vec<String>)> = songs
            .per_package
            .iter()
            .map(|(p, w)| (*p, w.sounds.clone()))
            .collect();
        assert_eq!(
            sounds,
            [
                (
                    Package::Map(2),
                    vec!["Thunder9".into(), "Rain1".into(), "Rain2".into()]
                ),
                (Package::Map(0), vec!["Rain1".into()]),
            ]
        );
    }

    #[test]
    fn a_parallel_page_that_asks_switches_and_sets_the_panorama_is_pure() {
        assert!(pure_page(&backdrop_setter()));
        // A common event with the panorama is not: `pure` is theirs, and
        // nothing owes them someone else's `ChangePBG`.
        assert!(!pure(&backdrop_setter()));
    }

    #[test]
    fn a_page_that_writes_a_variable_or_calls_is_not_pure() {
        let mut page = backdrop_setter();
        page.insert(0, c(CONTROL_VARS, 0, vec![0, 174, 174, 0, 0, 1, 0]));
        assert!(!pure_page(&page));
        let mut page = backdrop_setter();
        page.insert(0, c(CALL_EVENT, 0, vec![0, 38, 0]));
        assert!(!pure_page(&page));
        // And a branch on a variable reads what nobody owes it.
        let page = vec![
            c(COND_BRANCH, 0, vec![1, 174, 0, 50, 1, 0]),
            c(COND_END, 0, vec![]),
        ];
        assert!(!pure_page(&page));
    }
}
