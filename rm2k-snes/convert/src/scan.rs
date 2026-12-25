//! What the converter deduces from the whole cartridge before converting
//! any map: which actors can end up leading the party, which items and
//! members can be in it, where the timer can run, and whether some map
//! sets rain. The input is the cartridge's maps and the database; the
//! output, sets of ids.

use crate::compiler;
use crate::fail::Result;
use crate::game::{Command, Database, GameMap};
use rm2k_rules::switches::turned_on_by;
use rm2k_snes_events::answer::Scan;
use rm2k_snes_events::codes::*;
use std::collections::{BTreeMap, BTreeSet};

/// `ChangePartyMembers`' first parameter: add or remove; and its second:
/// the actor's id is the third parameter itself.
pub const PARTY_ADD: i32 = 0;
pub const PARTY_REMOVE: i32 = 1;
pub const PARTY_FIXED_ID: i32 = 0;
/// `WeatherEffects`' rain, and `TimerOperation`'s stop.
const WEATHER_RAIN: i32 = rm2k_snes_mapdata::engine::WEATHER_RAIN as i32;
const WEATHER_SAND: i32 = rm2k_snes_mapdata::engine::WEATHER_SAND as i32;
const TIMER_START: i32 = rm2k_snes_mapdata::engine::TIMER_START as i32;
const TIMER_STOP: i32 = 2;
/// `CallEvent`'s first parameter when it calls a common event.
const CALL_COMMON: i32 = 0;

/// The party, to simulate its changes when converting. `Game_Party::
/// AddActor`/`RemoveActor`: adding one who is already there does not
/// duplicate it nor move it, adding with a full party does nothing, and
/// removing one who is not there does nothing either. The order decides
/// who the leader is, that is, which sprite is drawn.
#[derive(Debug, Clone)]
pub struct PartyState {
    pub party: Vec<i32>,
}

impl PartyState {
    pub fn new(party: &[i32]) -> PartyState {
        PartyState {
            party: party.to_vec(),
        }
    }

    pub fn change_party(&mut self, operation: i32, actor: i32) {
        if operation == PARTY_REMOVE {
            if let Some(at) = self.party.iter().position(|&a| a == actor) {
                self.party.remove(at);
            }
        } else if !self.party.contains(&actor)
            && self.party.len() < rm2k_snes_mapdata::engine::PARTY_MAX as usize
        {
            self.party.push(actor);
        }
    }

    pub fn leader(&self) -> Option<i32> {
        self.party.first().copied()
    }
}

/// A fixed-id `ChangePartyMembers`, as `(operation, actor)`.
fn party_change(cmd: &Command) -> Option<(i32, i32)> {
    let p = &cmd.parameters;
    (cmd.code == CHANGE_PARTY_MEMBERS && p.len() >= 3 && p[1] == PARTY_FIXED_ID)
        .then(|| (p[0], p[2]))
}

/// The commands the sweeps below look at: the pages of the cartridge's
/// maps, the common events' and `extra`, the test pages'. Over every page,
/// whether it compiles or not.
#[derive(Clone, Copy)]
pub struct Commands<'a> {
    pub maps: &'a [&'a GameMap],
    pub common_events: &'a BTreeMap<i32, Vec<Command>>,
    pub extra: &'a [Command],
}

impl<'a> Commands<'a> {
    /// The test pages' and the maps', without the common events.
    fn pages(self) -> impl Iterator<Item = &'a Command> {
        self.extra
            .iter()
            .chain(self.maps.iter().copied().flat_map(GameMap::all_commands))
    }

    /// Every one of them.
    fn all(self) -> impl Iterator<Item = &'a Command> {
        self.pages().chain(self.common_events.values().flatten())
    }

    /// The same without the maps' pages: what can run on any map.
    pub fn without_maps(self) -> Commands<'a> {
        Commands { maps: &[], ..self }
    }
}

/// Whether some page of these maps, of the common events or of the test
/// pages sets rain: then the cartridge carries the drops —which maps, says
/// [`rain_reach`]—. The common events too since 2026-12-15, as
/// [`has_sandstorm`] and `rain_reach` already looked at them: a game whose
/// only rain a common event sets built without the drops, and its rain was
/// not drawn.
pub fn has_rain(commands: Commands) -> bool {
    commands
        .all()
        .any(|c| c.code == WEATHER_EFFECTS && c.parameters.first() == Some(&WEATHER_RAIN))
}

/// The graphics a `ChangeSpriteAssociation` of these commands gives, but
/// only to actors that are not in `leaders`: the hero can never show them,
/// since the console draws the leader's. Every map's graphics table carries
/// them all the same —see `associations` in rm2k-snes-events—, so this is
/// what tells them apart: a map whose leaders have no graphic keeps the
/// hero's block of the sprite bank only for the graphics he can take
/// (`hero_takes` in Wally's request). Over every page, whether it compiles
/// or not, as `associations` does.
pub fn others_dressed(commands: Commands, leaders: &[i32]) -> BTreeSet<(String, i64)> {
    let mut others = BTreeSet::new();
    let mut leads = BTreeSet::new();
    for c in commands.all() {
        if c.code != CHANGE_SPRITE_ASSOCIATION || c.parameters.len() < 2 {
            continue;
        }
        let pair = (c.string.clone(), c.parameters[1] as i64);
        if leaders.contains(&c.parameters[0]) {
            leads.insert(pair);
        } else {
            others.insert(pair);
        }
    }
    others.retain(|pair| !leads.contains(pair));
    others
}

/// Whether some page of these commands starts a sandstorm: then every map
/// carries its grains, as with the rain, and the runtime assembles the
/// sandstorm —see `sandstorm.s`—.
pub fn has_sandstorm(commands: Commands) -> bool {
    commands
        .all()
        .any(|c| c.code == WEATHER_EFFECTS && c.parameters.first() == Some(&WEATHER_SAND))
}

/// Whether some `Teleport` of these commands asks for a facing —RPG Maker
/// 2003's fourth parameter—: then the runtime assembles
/// `OP_TELEPORT_FACING`, which without it ends the page. The question is
/// the compiler's own, so the two cannot disagree: see `teleport_facing` in
/// rm2k-snes-events. Over every page, whether it compiles or not: one more
/// than needed only costs the runtime its bytes.
pub fn teleports_with_a_facing(commands: Commands) -> bool {
    use rm2k_snes_events::compile::teleport_facing;
    commands
        .all()
        .any(|c| c.code == TELEPORT && teleport_facing(&c.parameters).is_some())
}

/// Whether some `MessageOptions` of these commands takes the window's
/// background away —its first parameter at 1—: then the emission bakes
/// every map with a layer above for a message over it, see `layer_text` in
/// rm2k-snes-mapdata.
pub fn transparent_messages(commands: Commands) -> bool {
    commands
        .all()
        .any(|c| c.code == MESSAGE_OPTIONS && c.parameters.first() == Some(&1))
}

/// Whether some message box of these commands types a text colour other
/// than 0, `\c[n]`: then the message window keeps an entry for the box's
/// ink —see `inks` in rm2k-snes-screens' `message_window.rs`—, which a
/// cartridge without one leaves to the maps. Line by line, as written: a
/// colour is a colour in whichever box the reflow puts it.
pub fn types_a_colour(commands: Commands) -> bool {
    use rm2k_snes_text::refit::{control_of, escape_tail, Control};
    // A comment's lines too: a `ShowWindow`'s text is composed with the
    // boxes' ink —see rm2k-snes-events' `windows`—, and a comment that is
    // not one only costs the window an entry.
    commands.all().any(|c| {
        // And the names a `ChangeHeroName` gives, whose escapes a box reads.
        c.code == CHANGE_HERO_NAME && names_a_colour(&c.string)
            || matches!(c.code, SHOW_MESSAGE | SHOW_MESSAGE_2 | COMMENT_2)
                && escape_tail(std::slice::from_ref(&c.string)).is_ok_and(|t| {
                    t.lines
                        .iter()
                        .flat_map(|l| l.chars())
                        .any(|ch| matches!(control_of(ch), Some(Control::Colour(n)) if n > 0))
                })
    })
}

/// Whether an actor's name types a colour in the box that writes it: some
/// `\c`, or a backslash at its end, which the name after it may make one
/// —RPG_RT puts the names in the text before it reads its escapes, see the
/// runtime's `actor_names.s`—. `\C[0]` alone counts too: it only costs the
/// window an entry.
pub fn names_a_colour(name: &str) -> bool {
    let mut chars = name.chars();
    while let Some(c) = chars.next() {
        if c == '\\' && matches!(chars.next(), None | Some('c' | 'C')) {
            return true;
        }
    }
    false
}

/// How many window ids the `ShowWindow`s of these commands name —RPG Maker
/// 2000 PLUS's, a comment that starts with `@window`, see
/// rm2k-snes-events' `windows`—: the slots the runtime keeps, and none
/// assembles `show_window.s`. A directive written wrong is the compiler's
/// to stop on.
pub fn window_slots(commands: Commands) -> usize {
    use rm2k_snes_events::windows::{directive, Directive};
    let mut ids = BTreeSet::new();
    for c in commands.all().filter(|c| c.code == COMMENT) {
        if let Ok(Some(Directive::Show(w))) = directive(&c.string, &[]) {
            ids.insert(w.id);
        }
    }
    ids.len()
}

/// Whether some `ShowWindow` of these commands is a list, `cursor
/// <variable>`: the cartridge carries the System's cursor for them only
/// then.
pub fn window_lists(commands: Commands) -> bool {
    use rm2k_snes_events::windows::{directive, Directive};
    commands.all().any(|c| {
        c.code == COMMENT
            && matches!(directive(&c.string, &[]), Ok(Some(Directive::Show(w))) if w.cursor.is_some())
    })
}

/// The commands of each page that compiles, by its map, with a `CallEvent`
/// to a common event walked in place —eight deep at most—: what
/// `timer_reach` and `sandstorm_reach` follow.
fn walked_pages<'c>(
    maps: &[&'c GameMap],
    scan: &Scan,
    common_events: &'c BTreeMap<i32, Vec<Command>>,
) -> Result<Vec<(i32, Vec<&'c Command>)>> {
    fn walk<'c>(
        commands: &'c [Command],
        common_events: &'c BTreeMap<i32, Vec<Command>>,
        depth: u32,
        out: &mut Vec<&'c Command>,
    ) {
        for cmd in commands {
            out.push(cmd);
            let p = &cmd.parameters;
            if cmd.code == CALL_EVENT && p.len() >= 2 && p[0] == CALL_COMMON && depth < 8 {
                if let Some(body) = common_events.get(&p[1]) {
                    walk(body, common_events, depth + 1, out);
                }
            }
        }
    }
    let mut walked = Vec::new();
    for map in maps {
        let compiling = compiler::compiling_pages(scan, map.id)?;
        for (e, event) in map.events.iter().enumerate() {
            for (k, page) in event.pages.iter().enumerate() {
                if compiling.contains(&(e as i64, k as i64)) {
                    let mut out = Vec::new();
                    walk(&page.commands, common_events, 0, &mut out);
                    walked.push((map.id, out));
                }
            }
        }
    }
    Ok(walked)
}

/// The maps of the ROM where a sandstorm can be blowing: the ones that
/// carry its grains, which cost four colours of a sprite palette and four
/// tiles. The overlay costs nothing per map and is drawn wherever the
/// weather is a sandstorm; this is only where the grains go.
///
/// The weather is global in RM2k, like the timer, and it is walked like
/// `timer_reach` walks the timer —in order, without the branches, a
/// `Teleport` while it blows carrying it to its destination, a page of a
/// reached map starting with it blowing— with one difference: **the map a
/// page starts it on is reached only if the page does not leave it
/// afterwards**. Zounds starts its Death Desert's storm in the jump out of
/// map 34, with the screen erased, and counting 34 would carry the storm
/// out of every exit of 34 into the rest of the game. A `WeatherEffects`
/// of any other type stops it.
///
/// **And a map it is stopped on before the screen comes back is not
/// reached**: a door that erases the screen, jumps, stops it and shows the
/// screen is how a room keeps its weather to itself. Until 2026-12-23 the
/// jump counted by itself, and Ib's one rainy room carried the rain out of
/// its only door into the whole game, where it weighed against two scenes'
/// Garry: see `loses_more` in Wally.
///
/// It can only fail by leaving a map without grains —a branch that does
/// not jump, a page whose switches nobody knows here—, and there the
/// overlay is still drawn.
pub fn sandstorm_reach(
    maps: &[&GameMap],
    scan: &Scan,
    common_events: &BTreeMap<i32, Vec<Command>>,
) -> Result<BTreeSet<i32>> {
    weather_reach(maps, scan, common_events, WEATHER_SAND)
}

/// The maps of the ROM where it can be raining, walked as
/// [`sandstorm_reach`] walks the sandstorm; every map if a common event or
/// a test page sets rain, since those can run anywhere. It does not decide
/// where the drops go —every map carries them if some page sets rain, see
/// [`has_rain`]—, only whether a raindrop drawn with a colour that is not
/// its own can ever be seen on a map: Wally weighs it against a character
/// a route dresses there (`loses_more`).
pub fn rain_reach(
    maps: &[&GameMap],
    scan: &Scan,
    common_events: &BTreeMap<i32, Vec<Command>>,
    extra: &[Command],
) -> Result<BTreeSet<i32>> {
    let rains =
        |c: &Command| c.code == WEATHER_EFFECTS && c.parameters.first() == Some(&WEATHER_RAIN);
    if extra.iter().any(rains) || common_events.values().flatten().any(rains) {
        return Ok(maps.iter().map(|m| m.id).collect());
    }
    weather_reach(maps, scan, common_events, WEATHER_RAIN)
}

/// The maps of the ROM a `WeatherEffects` of type `weather` can reach: see
/// [`sandstorm_reach`].
fn weather_reach(
    maps: &[&GameMap],
    scan: &Scan,
    common_events: &BTreeMap<i32, Vec<Command>>,
    weather: i32,
) -> Result<BTreeSet<i32>> {
    let in_rom: BTreeSet<i32> = maps.iter().map(|m| m.id).collect();
    let walked = walked_pages(maps, scan, common_events)?;
    let mut reach = BTreeSet::new();
    let mut grew = true;
    while grew {
        grew = false;
        for (map_id, commands) in &walked {
            let mut here = *map_id;
            let mut blowing = reach.contains(map_id);
            let mut started_here = false;
            // Whether the page has the screen erased, and the map it landed on
            // like that, with the weather still on: nobody has seen it there.
            let mut dark = false;
            let mut landed = None;
            let mut found = Vec::new();
            for cmd in commands {
                let p = &cmd.parameters;
                if cmd.code == TELEPORT && !p.is_empty() {
                    landed = None;
                    here = p[0];
                    started_here = false;
                    if blowing {
                        landed = Some(here);
                    }
                    if !dark {
                        found.extend(landed.take());
                    }
                } else if cmd.code == ERASE_SCREEN {
                    dark = true;
                } else if cmd.code == SHOW_SCREEN {
                    dark = false;
                    found.extend(landed.take());
                } else if cmd.code == WEATHER_EFFECTS && !p.is_empty() {
                    blowing = p[0] == weather;
                    started_here = blowing;
                    if !blowing {
                        landed = None;
                    }
                }
            }
            found.extend(landed);
            if started_here {
                found.push(here);
            }
            for map in found {
                if in_rom.contains(&map) && reach.insert(map) {
                    grew = true;
                }
            }
        }
    }
    Ok(reach)
}

/// The maps of the ROM where one of `switches` can be on, when only the maps'
/// pages turn them on: where a page turns one on, and wherever a `Teleport`
/// takes it from a map it can be on on.
///
/// **It fails by too many maps and never by too few**, unlike
/// [`timer_reach`]: what is asked is where a picture can be seen that has to
/// be, the project's `[graphics] hud`. So every page of a map it reaches
/// starts with it on, whatever the page waits for, and a page that turns it
/// off carries it no further only on the way it does: past the end of a
/// branch it may not have been taken, past a label the page may have come from
/// anywhere, and a map event it calls may have turned it on. The project names
/// the maps this counts and the player never sees it on: `[graphics]
/// hud_never_in`.
pub fn switch_reach(
    maps: &[&GameMap],
    scan: &Scan,
    common_events: &BTreeMap<i32, Vec<Command>>,
    switches: &BTreeSet<i32>,
) -> Result<BTreeSet<i32>> {
    let in_rom: BTreeSet<i32> = maps.iter().map(|m| m.id).collect();
    // Where a page that goes back to a place written down may land: the maps
    // where one is.
    let notes = |c: &Command| c.code == MEMORIZE_LOCATION;
    let anywhere = common_events.values().flatten().any(notes);
    let noted: BTreeSet<i32> = maps
        .iter()
        .filter(|m| anywhere || m.all_commands().any(notes))
        .map(|m| m.id)
        .collect();
    let mut out = BTreeSet::new();
    for &switch in switches {
        // The pages that compile, and whether each turns it on somewhere: by its
        // commands, those of the common events it calls, or its route.
        let mut pages: Vec<(i32, Carried)> = Vec::new();
        for map in maps {
            let compiling = compiler::compiling_pages(scan, map.id)?;
            for (e, event) in map.events.iter().enumerate() {
                for (k, page) in event.pages.iter().enumerate() {
                    if compiling.contains(&(e as i64, k as i64)) {
                        let mut page_of = Carried::of(&page.commands, common_events, switch);
                        page_of.turns_on |= page.switches_on.contains(&switch);
                        pages.push((map.id, page_of));
                    }
                }
            }
        }
        let turned_on: BTreeSet<i32> =
            (pages.iter().filter(|p| p.1.turns_on).map(|p| p.0)).collect();
        if turned_on.is_empty() {
            continue;
        }
        let mut reach = turned_on.clone();
        // A common event can run on any map it reaches.
        for body in common_events.values() {
            reach.extend(Carried::of(body, common_events, switch).to(true, true, &noted));
        }
        reach.retain(|m| in_rom.contains(m));
        let mut grew = true;
        while grew {
            grew = false;
            for (map, page) in &pages {
                for to in page.to(reach.contains(map), turned_on.contains(map), &noted) {
                    grew |= in_rom.contains(&to) && reach.insert(to);
                }
            }
        }
        out.extend(reach);
    }
    Ok(out)
}

/// A page's or a common event's commands, for [`switch_reach`]: with those of
/// the common events they call in place, each with how many blocks it is in.
struct Carried<'c> {
    commands: Vec<(i32, &'c Command)>,
    switch: i32,
    turns_on: bool,
}

impl<'c> Carried<'c> {
    fn of(
        commands: &'c [Command],
        common_events: &'c BTreeMap<i32, Vec<Command>>,
        switch: i32,
    ) -> Carried<'c> {
        let mut out = Vec::new();
        indented(commands, common_events, 0, 0, &mut out);
        let on = |c: &Command| turned_on_by((c.code, &c.parameters)).has(switch);
        Carried {
            turns_on: out.iter().any(|(_, c)| on(c)),
            commands: out,
            switch,
        }
    }

    /// The maps its `Teleport`s may take the switch to, if it `starts` with it
    /// on or not; `called`, whether a map event's page it calls may turn it on;
    /// `noted`, where a `RecallToLocation` may land.
    fn to(&self, starts: bool, called: bool, noted: &BTreeSet<i32>) -> BTreeSet<i32> {
        let mut out = BTreeSet::new();
        let mut on = starts;
        // What it was at the start of each block it is in.
        let mut blocks: Vec<bool> = Vec::new();
        for (indent, c) in &self.commands {
            while blocks.len() > *indent as usize {
                on |= blocks.pop().expect("one was pushed");
            }
            while blocks.len() < *indent as usize {
                blocks.push(on);
            }
            let p = &c.parameters;
            match c.code {
                _ if turned_on_by((c.code, p)).has(self.switch) => on = true,
                CONTROL_SWITCHES => {
                    on &= !match p[..] {
                        [0, first, ..] => first == self.switch,
                        [1, first, last, ..] => (first..=last).contains(&self.switch),
                        _ => false,
                    };
                }
                LABEL | LOOP => on |= starts || self.turns_on,
                CALL_EVENT if p.first() != Some(&CALL_COMMON) => on |= called,
                TELEPORT if on => out.extend(p.first()),
                RECALL_TO_LOCATION if on => out.extend(noted),
                _ => {}
            }
        }
        out
    }
}

/// `commands` with those of the common events they call in place, eight deep
/// at most, each with how many blocks it is in.
fn indented<'c>(
    commands: &'c [Command],
    common_events: &'c BTreeMap<i32, Vec<Command>>,
    base: i32,
    depth: u32,
    out: &mut Vec<(i32, &'c Command)>,
) {
    for cmd in commands {
        let at = base + cmd.indent.max(0);
        out.push((at, cmd));
        let p = &cmd.parameters;
        if cmd.code == CALL_EVENT && p.len() >= 2 && p[0] == CALL_COMMON && depth < 8 {
            if let Some(body) = common_events.get(&p[1]) {
                indented(body, common_events, at, depth + 1, out);
            }
        }
    }
}

/// The maps of the ROM where the timer can be seen running: the ones that
/// carry its digits, which cost a sprite palette.
///
/// **A start says whether the timer shows**, its fourth parameter, and one
/// that does not hides it as a stop does: games count with it unseen —Ib,
/// the three seconds after a hit—. Until 2026-12-23 any start counted, and
/// all of Ib's maps kept colours for digits no page of it ever shows.
///
/// In RM2k the timer is global: once started it is seen in any map it is
/// carried to. So it is the maps where a page that compiles starts it,
/// plus the ones a `Teleport` takes it to while it runs, until a page
/// stops it. Each page is walked **in order and without looking at its
/// branches**, following the map it is on: a start after a `Teleport` is
/// the destination's, and a `Teleport` after a stop does not carry it. A
/// page of a map the timer reaches starts with it running. A `CallEvent` to
/// a common event walks its commands in place.
///
/// It is an approximation, and **it fails both ways**, because which page
/// runs with the timer running depends on switches nobody knows here: by
/// **too many maps**, following a `Teleport` that never happens while it
/// runs, and by **too few**, taking a stop inside a branch that is not
/// taken as if it always ran. A map left without digits does not show
/// them; one with them for nothing costs a sprite palette. That is what
/// `never` is for: the maps the game says the timer never runs in although
/// a page takes it there —`[graphics] timer_never_runs_in`, each with its
/// reason—. And `stays`, the maps it does run in but the walk does not
/// carry it out of —`[graphics] timer_stays_in`—: their pages start with it
/// stopped. A hub of the story needs it, because the walk follows every
/// cutscene that leaves it, and from ABL's Paradise (108) that is the rest
/// of the game.
///
/// **Looking at the pages' switches does not mend it** —measured over ABL
/// on 2026-12-15, the task `the-timer-s-reach-does-not-look-at-switches` in
/// the-advocate-work—: a page whose condition names a switch nothing turns
/// on while the timer runs, skipped, still let it reach both 66 and 108 by
/// other doors, and lost most of the maps it does run in, whose pages look
/// at switches the story turned on long before it started. What a switch
/// says is a question about the order of things in time, which a walk
/// without time cannot answer.
///
/// **And the maps with a counter**, which draws a variable with the same
/// digits: a page that calls one of `counters` asks for them whether the
/// timer runs there or not. It is the call and not the bytecode because
/// the compiler's first answer does not know the counters.
pub fn timer_reach(
    maps: &[&GameMap],
    scan: &Scan,
    common_events: &BTreeMap<i32, Vec<Command>>,
    never: &BTreeSet<i32>,
    stays: &BTreeSet<i32>,
    counters: &BTreeSet<i32>,
) -> Result<BTreeSet<i32>> {
    let in_rom: BTreeSet<i32> = maps.iter().map(|m| m.id).collect();
    let walked = walked_pages(maps, scan, common_events)?;
    let mut reach = BTreeSet::new();
    let mut counted = BTreeSet::new();
    let mut grew = true;
    while grew {
        grew = false;
        for (map_id, commands) in &walked {
            let mut here = *map_id;
            let mut running = reach.contains(map_id) && !stays.contains(map_id);
            for cmd in commands {
                let p = &cmd.parameters;
                if cmd.code == CALL_EVENT
                    && p.len() >= 2
                    && p[0] == CALL_COMMON
                    && counters.contains(&p[1])
                {
                    counted.insert(here);
                    continue;
                }
                if cmd.code == TELEPORT && !p.is_empty() {
                    here = p[0];
                } else if cmd.code == TIMER_OPERATION && !p.is_empty() {
                    if p[0] == TIMER_START {
                        // Missing, it does not compile: see `TIMER_OPERATION`
                        // in the event compiler.
                        running = p.get(3).is_some_and(|&shown| shown != 0);
                    } else if p[0] == TIMER_STOP {
                        running = false;
                    } else {
                        continue;
                    }
                } else {
                    continue;
                }
                if never.contains(&here) {
                    running = false;
                }
                if running && in_rom.contains(&here) && !reach.contains(&here) {
                    reach.insert(here);
                    grew = true;
                }
            }
        }
    }
    Ok(reach
        .union(&counted.intersection(&in_rom).copied().collect())
        .copied()
        .collect())
}

/// A batch of consecutive `ChangePartyMembers`, as `(operation, actor)`.
pub type Batch = Vec<(i32, i32)>;

/// The `ChangePartyMembers` of the pages that compile, map by map, page by
/// page and in order: **in batches of consecutive commands**, and the
/// leader is looked at the end of each one. `ChangePartyMembers` stuck
/// together run in the same frame, so the hero is not drawn with the
/// mid-batch leader: looking after each command, a page that removes
/// everyone before adding someone back left three possible leaders more,
/// with their poses and colors in every map of the cartridge. A page
/// without any is not listed.
///
/// **A `CallEvent` to a common event is walked in place**, and so are the
/// ones that common event calls: in RPG Maker 2000 a common event changes
/// the party like the page that called it, and the test game's arena
/// team, put in by a common event its autostart page called, walked
/// undrawn and had no names in the battle's band. The call itself ends a
/// batch, as any other command: one more batch can only add a leader. See
/// [`walk_party`] for the loops.
///
/// And **the parallel and autostart common events, `everywhere`**, which
/// run on whatever map their switch is on in —or on every map, without
/// one—, are one more entry after the maps', each a page: they are played
/// as a map is, from the cartridge's party, and any leader they leave is
/// one for every map, as a page's is. A common event no compiling page
/// calls and that is not one of those changes nobody's party, and adds no
/// leader.
pub fn party_changes(
    maps: &[&GameMap],
    scan: &Scan,
    common_events: &BTreeMap<i32, Vec<Command>>,
    everywhere: &BTreeSet<i32>,
) -> Result<Vec<Vec<Vec<Batch>>>> {
    let changing = commons_changing_the_party(common_events);
    let mut out = Vec::new();
    for map in maps {
        let compiling = compiler::compiling_pages(scan, map.id)?;
        let mut pages: Vec<Vec<Batch>> = Vec::new();
        for (e, event) in map.events.iter().enumerate() {
            for (k, page) in event.pages.iter().enumerate() {
                if !compiling.contains(&(e as i64, k as i64)) {
                    continue;
                }
                let batches = party_batches(&page.commands, common_events, &changing);
                if !batches.is_empty() {
                    pages.push(batches);
                }
            }
        }
        out.push(pages);
    }
    let global: Vec<Vec<Batch>> = everywhere
        .iter()
        .filter_map(|n| common_events.get(n))
        .map(|body| party_batches(body, common_events, &changing))
        .filter(|batches| !batches.is_empty())
        .collect();
    if !global.is_empty() {
        out.push(global);
    }
    Ok(out)
}

/// A page's `ChangePartyMembers` in batches, with its calls to common
/// events walked in place: see [`party_changes`].
fn party_batches(
    commands: &[Command],
    common_events: &BTreeMap<i32, Vec<Command>>,
    changing: &BTreeSet<i32>,
) -> Vec<Batch> {
    let mut stream = Vec::new();
    walk_party(
        commands,
        common_events,
        changing,
        &mut Vec::new(),
        &mut stream,
    );
    let mut batches: Vec<Batch> = Vec::new();
    let mut open = false;
    for item in stream {
        match item {
            None => open = false,
            Some(change) => {
                if !open {
                    batches.push(Vec::new());
                    open = true;
                }
                batches.last_mut().unwrap().push(change);
            }
        }
    }
    batches
}

/// The party changes of `commands` in order, `None` for any other command
/// —what ends a batch—, with each `CallEvent` to one of the `changing`
/// common events followed by that common event's own, walked the same
/// way.
///
/// **A loop of calls is cut where it closes**: a common event already on
/// the way down from the page —`path`— is not walked again from inside
/// itself. RM2k runs such a loop for as long as a switch or a branch lets
/// it, and how many turns is not known here; walked once, each of its
/// `ChangePartyMembers` is already played from the party the way in
/// leaves. A common event called twice in a row, not inside itself, is
/// walked twice: that is no loop.
pub fn walk_party(
    commands: &[Command],
    common_events: &BTreeMap<i32, Vec<Command>>,
    changing: &BTreeSet<i32>,
    path: &mut Vec<i32>,
    out: &mut Vec<Option<(i32, i32)>>,
) {
    for cmd in commands {
        out.push(party_change(cmd));
        if let Some(n) = called_common(cmd) {
            if changing.contains(&n) && !path.contains(&n) {
                if let Some(body) = common_events.get(&n) {
                    path.push(n);
                    walk_party(body, common_events, changing, path, out);
                    path.pop();
                    out.push(None);
                }
            }
        }
    }
}

/// The common event a `CallEvent` calls, if it calls one.
fn called_common(cmd: &Command) -> Option<i32> {
    let p = &cmd.parameters;
    (cmd.code == CALL_EVENT && p.len() >= 2 && p[0] == CALL_COMMON).then(|| p[1])
}

/// The common events with a `ChangePartyMembers` of their own or in one
/// they call, at any depth: the only ones [`walk_party`] goes into, so a
/// menu of common events calling each other is not walked from every page
/// that opens it. To a fixed point, which a loop of calls reaches as any
/// other.
pub fn commons_changing_the_party(common_events: &BTreeMap<i32, Vec<Command>>) -> BTreeSet<i32> {
    let mut changing: BTreeSet<i32> = common_events
        .iter()
        .filter(|(_, body)| body.iter().any(|c| party_change(c).is_some()))
        .map(|(&n, _)| n)
        .collect();
    loop {
        let more: Vec<i32> = common_events
            .iter()
            .filter(|(n, _)| !changing.contains(n))
            .filter(|(_, body)| {
                body.iter()
                    .filter_map(called_common)
                    .any(|m| changing.contains(&m))
            })
            .map(|(&n, _)| n)
            .collect();
        if more.is_empty() {
            return changing;
        }
        changing.extend(more);
    }
}

/// The actors that can end up drawn as the hero in this ROM: the party it
/// starts with, plus the ones some `ChangePartyMembers` of a page that
/// compiles puts first. **The party is reset in each map**: the actor table
/// is per map, so the question is who can lead while that map is loaded,
/// and not what happened in the directory's previous maps.
///
/// Each map is played three ways, and every leader any of them leaves after
/// a batch counts: all its pages in file order on one party, as always;
/// **each page on its own** from the cartridge's party; and each page on
/// its own from an **empty party**, if some page, played on its own, ends
/// with nobody in it. The pages of a map's events are alternatives as often
/// as a sequence, and which one runs —and with which party the map was
/// entered— depends on switches that are not known here. Dooms 2 is both:
/// map 1 is a row of candidates, each one's page taking the narrator out
/// and putting its character in, and some take him out alone and teleport,
/// so the party arrives empty at the map where the story's hero joins.
/// Played only in file order, every candidate after the first went in
/// behind them, the hero who joined an empty party went in behind the
/// narrator, and none was in any map's actor table: they walked undrawn.
///
/// The empty start asks for a page that **ends** empty, and not a batch: a
/// page that empties the party and fills it again in the same run —ABL's
/// car chase— does not leave a map to be entered with nobody, and taking
/// it as one made every actor some page adds a leader, with a palette of
/// their own on each map that shows them as an event.
///
/// And a fourth way: each page on its own from **the party it presumes**,
/// the actors it removes before adding them, where only a hand-over
/// counts: an actor the page puts in **behind** someone, who the page's
/// removals then leave in front. A party built across maps is out of reach
/// of the three above: Vampires Dawn's intro leaves the Boy alone through
/// two maps' pages, and the Introhaus' page that adds Asgar and removes
/// the Boy, played from the cartridge's party, left Unsichtbar leading,
/// so Asgar walked undrawn from there on. The presumed actors themselves
/// do not count: in which order they stood is not known, and whoever puts
/// them in front is another page, which counts them. Nor does one who
/// joins with the presumed already gone: "take out whoever of these is
/// there, then put this one in" —ABL's debug room's doors, which pick a
/// companion— presumes nothing, and from an empty party it is the third
/// way's, when the game can empty it. Playing every page from every party
/// some page leaves, to a fixed point, saw Asgar too, but ignoring the
/// story's order it made eight of ABL's actors leaders that never lead,
/// each with a palette where it stands as an event.
pub fn possible_leaders(changes: &[Vec<Vec<Batch>>], party: &[i32]) -> Vec<i32> {
    let play = |state: &mut PartyState, batch: &[(i32, i32)]| {
        for &(operation, actor) in batch {
            state.change_party(operation, actor);
        }
    };
    let ends_empty = |page: &[Batch]| {
        let mut state = PartyState::new(party);
        page.iter().for_each(|batch| play(&mut state, batch));
        state.leader().is_none()
    };
    let mut starts = vec![party.to_vec()];
    if changes.iter().flatten().any(|page| ends_empty(page)) {
        starts.push(Vec::new());
    }
    let mut actors = leaders_in_file_order(changes, party);
    let mut add = |state: &PartyState| {
        if let Some(leader) = state.leader() {
            if !actors.contains(&leader) {
                actors.push(leader);
            }
        }
    };
    for pages in changes {
        for start in &starts {
            for page in pages {
                let mut state = PartyState::new(start);
                for batch in page {
                    play(&mut state, batch);
                    add(&state);
                }
            }
        }
    }
    for page in changes.iter().flatten() {
        let presumed = presumed_party(page);
        if presumed.is_empty() {
            continue;
        }
        let mut state = PartyState::new(&presumed);
        // Who the page put in behind someone: the hand-overs.
        let mut behind = BTreeSet::new();
        for batch in page {
            for &(operation, actor) in batch {
                let before = state.party.len();
                state.change_party(operation, actor);
                if operation != PARTY_REMOVE && before > 0 && state.party.len() > before {
                    behind.insert(actor);
                }
            }
            if let Some(leader) = state.leader() {
                if behind.contains(&leader) && !actors.contains(&leader) {
                    actors.push(leader);
                }
            }
        }
    }
    actors
}

/// The party a page presumes: the actors it removes before it adds them,
/// in that order. See [`possible_leaders`]' fourth way.
///
/// **None, if they do not fit in one party**: then they never stood
/// together, and the page is a sweep of whoever of them is there, as
/// ABL's common event 35 is —after a battle it takes out each of the
/// eighteen shapes Lerle fought in and puts her back after each—. Cut to
/// the first four, as until 2026-12-10, it presumed four of her shapes
/// alone, and her joining behind them and their leaving made her a
/// leader, which she never is: Talan stands in front. The common events'
/// calls brought that page in, and the row cost ABL its last free bank.
fn presumed_party(page: &[Batch]) -> Vec<i32> {
    let mut presumed = Vec::new();
    let mut added = BTreeSet::new();
    for &(operation, actor) in page.iter().flatten() {
        if operation == PARTY_REMOVE {
            if !added.contains(&actor) && !presumed.contains(&actor) {
                presumed.push(actor);
            }
        } else {
            added.insert(actor);
        }
    }
    if presumed.len() > rm2k_snes_mapdata::engine::PARTY_MAX as usize {
        presumed.clear();
    }
    presumed
}

/// The first of [`possible_leaders`]' ways alone: each map's pages
/// in file order on one party, reset to `party` at each map. It is what
/// the parties the test pages start with are played with —see the
/// converter—: those parties are the tests', not the game's, and played
/// page by page or emptied they made leaders of actors the game never puts
/// first, with a palette of their own on every map that shows them.
pub fn leaders_in_file_order(changes: &[Vec<Vec<Batch>>], party: &[i32]) -> Vec<i32> {
    let mut actors: Vec<i32> = party.iter().take(1).copied().collect();
    for pages in changes {
        let mut state = PartyState::new(party);
        for batch in pages.iter().flatten() {
            for &(operation, actor) in batch {
                state.change_party(operation, actor);
            }
            if let Some(leader) = state.leader() {
                if !actors.contains(&leader) {
                    actors.push(leader);
                }
            }
        }
    }
    actors
}

/// The items that can be in the inventory with these maps in the ROM: the
/// ones some `ChangeItems` of any page gives, whether it compiles or not,
/// the ones some `OpenShop` sells, the ones some `ChangeEquipment` puts on
/// —RM2k equips one the party does not carry, and taking it off puts it in
/// the inventory—, the equipment the `actors` start with and the ones the
/// test pages give. A superset: one item too many costs its text in the
/// cartridge, one too few is not seen in the list, and an armor the
/// cartridge does not carry spares nobody a terrain's damage.
pub fn possible_items<'a>(
    maps: impl IntoIterator<Item = &'a GameMap>,
    actors: &[i32],
    db: &Database,
    extra: &[Command],
) -> Vec<i32> {
    let mut items = BTreeSet::new();
    for actor in actors {
        if let Some(a) = db.actors.get(actor) {
            let e = &a.initial_equipment;
            for i in [
                e.weapon_id,
                e.shield_id,
                e.armor_id,
                e.helmet_id,
                e.accessory_id,
            ] {
                if i != 0 {
                    items.insert(i);
                }
            }
        }
    }
    let mut sweep = |cmd: &Command| {
        let p = &cmd.parameters;
        if cmd.code == CHANGE_ITEMS && p.len() >= 5 && p[0] == 0 && p[1] == 0 {
            items.insert(p[2]);
        } else if cmd.code == OPEN_SHOP {
            items.extend(p.iter().skip(4).copied());
        } else if cmd.code == CHANGE_EQUIPMENT && p.len() >= 5 && p[2] == 0 && p[3] == 0 {
            // Equipping a constant item; unequipping names a slot instead.
            items.insert(p[4]);
        }
    };
    for map in maps {
        map.all_commands().for_each(&mut sweep);
    }
    extra.iter().for_each(&mut sweep);
    // One the database does not have —deleted after it was used— is
    // nothing in RM2k: it has no name to carry. Every one it has has its
    // byte in the inventory, which is as long as the database: see
    // `inventory_len` in rm2k-snes-battle.
    items
        .into_iter()
        .filter(|&i| 0 < i && db.items.contains_key(&i))
        .collect()
}

/// The items some enemy of these troops can drop —its `drop_id`—, so the
/// cartridge carries their name: the victory tells it and the menu's list
/// shows it. All the members, like the battle's tables.
pub fn drop_items(db: &Database, troops: &[i32]) -> BTreeSet<i32> {
    let mut out = BTreeSet::new();
    for n in troops {
        if let Some(troop) = db.troops.get(n) {
            for e in &troop.members {
                let drop = db.enemies.get(e).map_or(0, |e| e.drop_id);
                if 0 < drop && db.items.contains_key(&drop) {
                    out.insert(drop);
                }
            }
        }
    }
    out
}

/// The actors that can be in the party with these maps in the ROM: the
/// starting ones plus the ones any `ChangePartyMembers` of any page adds,
/// whether it compiles or not, or of any common event, whether something
/// calls it or not —the slots screen needs the face and the name of
/// whoever can show up in a saved game, and the battle's band their
/// name—. `party` can bring repeats and they are counted once.
pub fn possible_members<'a>(
    maps: impl IntoIterator<Item = &'a GameMap>,
    party: &[i32],
    common_events: &BTreeMap<i32, Vec<Command>>,
    extra: &[Command],
) -> Vec<i32> {
    let mut actors: Vec<i32> = Vec::new();
    for a in party {
        if !actors.contains(a) {
            actors.push(*a);
        }
    }
    let mut sweep = |cmd: &Command| {
        if let Some((operation, actor)) = party_change(cmd) {
            if operation == PARTY_ADD && !actors.contains(&actor) {
                actors.push(actor);
            }
        }
    };
    for map in maps {
        map.all_commands().for_each(&mut sweep);
    }
    common_events.values().flatten().for_each(&mut sweep);
    extra.iter().for_each(&mut sweep);
    actors.sort();
    actors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Event, Page};
    use rm2k_snes_events::answer::{Hex, ScanMap};

    #[test]
    fn a_name_types_a_colour_whole_or_cut() {
        for name in ["\\C[6]Not Lea", "Heal \\c[0]1/", "Rage \\C", "Heal \\"] {
            assert!(names_a_colour(name), "{name}");
        }
        // The other half of a cut one is counted by its backslash.
        for name in ["Hero", "C[0]Attack", "\\\\C[1]", "\\S[3]Slow", ""] {
            assert!(!names_a_colour(name), "{name}");
        }
    }

    #[test]
    fn a_renames_colour_takes_the_ink() {
        let none = BTreeMap::new();
        let rename = |name: &str| Command {
            string: name.to_string(),
            ..cmd(CHANGE_HERO_NAME, &[1])
        };
        assert!(types_a_colour(sweep(&[], &none, &[rename("\\C[6]Not")])));
        assert!(!types_a_colour(sweep(&[], &none, &[rename("Hiro")])));
    }

    fn cmd(code: i32, parameters: &[i32]) -> Command {
        Command {
            code,
            indent: 0,
            string: String::new(),
            parameters: parameters.to_vec(),
        }
    }

    /// What the sweeps look at: these maps, common events and test pages.
    fn sweep<'a>(
        maps: &'a [&'a GameMap],
        common_events: &'a BTreeMap<i32, Vec<Command>>,
        extra: &'a [Command],
    ) -> Commands<'a> {
        Commands {
            maps,
            common_events,
            extra,
        }
    }

    fn page(commands: Vec<Command>) -> Page {
        Page {
            id: 1,
            character_name: String::new(),
            dump_name: String::new(),
            character_index: 0,
            direction: 2,
            pattern: 1,
            layer: 0,
            animation_type: 0,
            translucent: false,
            trigger: 0,
            commands,
            switches_off: Vec::new(),
            switches_on: Vec::new(),
        }
    }

    fn map(id: i32, pages: Vec<Vec<Command>>) -> GameMap {
        GameMap {
            id,
            chipset_id: 1,
            width: 20,
            height: 15,
            scroll_type: 0,
            events: pages
                .into_iter()
                .enumerate()
                .map(|(k, c)| Event {
                    id: k as i32 + 1,
                    x: 0,
                    y: 0,
                    pages: vec![page(c)],
                })
                .collect(),
            twins: Vec::new(),
        }
    }

    /// A scan where every page of these maps compiles.
    fn everything_compiles(maps: &[&GameMap]) -> Scan {
        let maps = maps.iter().map(|m| ScanMap {
            id: m.id,
            compiled: (0..m.events.len())
                .map(|e| (e, 0, Hex::default()))
                .collect(),
            ..Default::default()
        });
        Scan {
            maps: maps.collect(),
            ..Default::default()
        }
    }

    fn party(op: i32, actor: i32) -> Command {
        cmd(CHANGE_PARTY_MEMBERS, &[op, PARTY_FIXED_ID, actor])
    }

    #[test]
    fn the_party_follows_rm2k_rules() {
        let mut state = PartyState::new(&[1, 2]);
        state.change_party(PARTY_ADD, 2);
        assert_eq!(
            state.party,
            [1, 2],
            "adding one who is there neither duplicates nor moves"
        );
        state.change_party(PARTY_REMOVE, 9);
        assert_eq!(state.party, [1, 2]);
        state.change_party(PARTY_REMOVE, 1);
        assert_eq!(state.leader(), Some(2));
        for actor in [3, 4, 5, 6] {
            state.change_party(PARTY_ADD, actor);
        }
        assert_eq!(state.party, [2, 3, 4, 5], "a full party takes nobody");
    }

    #[test]
    fn the_leader_is_looked_at_after_each_batch_and_the_party_resets_per_map() {
        // Removing everyone and adding someone back, in one batch, leaves no
        // leader in between; and map 2 starts again from the cartridge's
        // party, not from what map 1 left.
        let one = map(
            1,
            vec![vec![
                party(PARTY_REMOVE, 10),
                party(PARTY_ADD, 11),
                cmd(WAIT, &[1]),
                party(PARTY_ADD, 12),
            ]],
        );
        let two = map(2, vec![vec![party(PARTY_ADD, 13), party(PARTY_REMOVE, 10)]]);
        let maps = [&one, &two];
        let changes = party_changes(
            &maps,
            &everything_compiles(&maps),
            &BTreeMap::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(
            changes[0],
            vec![vec![
                vec![(PARTY_REMOVE, 10), (PARTY_ADD, 11)],
                vec![(PARTY_ADD, 12)]
            ]]
        );
        assert_eq!(possible_leaders(&changes, &[10]), [10, 11, 13]);
    }

    #[test]
    fn each_choice_of_a_map_and_a_party_emptied_elsewhere_bring_their_leader() {
        // Dooms 2's map 1: Will (5) tells the story, and each candidate is an
        // event whose page takes him out and puts its character in. Pages of
        // different events are alternatives, not a sequence: Bryan (3) leads
        // after his own page, even if Jonathan's (7) ran first in the file.
        // And Bob's (2) takes Will out alone and teleports: the party arrives
        // empty at map 3, where Bob joins and leads.
        let one = map(
            1,
            vec![
                vec![party(PARTY_REMOVE, 5), party(PARTY_ADD, 7)],
                vec![party(PARTY_REMOVE, 5), party(PARTY_ADD, 3)],
                vec![party(PARTY_REMOVE, 5)],
            ],
        );
        let three = map(3, vec![vec![party(PARTY_ADD, 2)]]);
        let maps = [&one, &three];
        let changes = party_changes(
            &maps,
            &everything_compiles(&maps),
            &BTreeMap::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(possible_leaders(&changes, &[5]), [5, 7, 3, 2]);
        // Without a page that ends with the party empty, an actor who joins
        // goes behind the one leading: the empty party is not supposed. Not
        // even if a page empties it and fills it again, like ABL's car
        // chase.
        let three_alone = [&three];
        let changes = party_changes(
            &three_alone,
            &everything_compiles(&three_alone),
            &BTreeMap::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(possible_leaders(&changes, &[5]), [5]);
        let chase = map(
            4,
            vec![
                vec![
                    party(PARTY_REMOVE, 5),
                    cmd(WAIT, &[1]),
                    party(PARTY_ADD, 20),
                ],
                vec![party(PARTY_ADD, 16)],
            ],
        );
        let maps = [&chase];
        let changes = party_changes(
            &maps,
            &everything_compiles(&maps),
            &BTreeMap::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(possible_leaders(&changes, &[5]), [5, 20]);
    }

    #[test]
    fn a_page_leads_from_the_party_it_presumes() {
        // Vampires Dawn's intro, which taro found playing on 2026-12-03: the
        // game starts with Unsichtbar (6); map 3 adds Valnar (1) and the Boy
        // (12) and takes Unsichtbar out, map 14 takes Valnar out, and the
        // Introhaus' page adds Asgar (2) and takes the Boy out. Played per
        // map from the cartridge's party, Asgar goes in behind Unsichtbar
        // and never leads; the page presumes the Boy, and from him Asgar is
        // left alone.
        let three = map(
            3,
            vec![vec![
                party(PARTY_ADD, 1),
                party(PARTY_REMOVE, 6),
                party(PARTY_ADD, 12),
                party(PARTY_REMOVE, 6),
            ]],
        );
        let fourteen = map(14, vec![vec![party(PARTY_REMOVE, 1), party(PARTY_ADD, 12)]]);
        let introhaus = map(27, vec![vec![party(PARTY_ADD, 2), party(PARTY_REMOVE, 12)]]);
        let maps = [&three, &fourteen, &introhaus];
        let changes = party_changes(
            &maps,
            &everything_compiles(&maps),
            &BTreeMap::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        let leaders = possible_leaders(&changes, &[6]);
        assert!(leaders.contains(&2), "Asgar never leads: {leaders:?}");
        // The presumed actors do not lead for being presumed: whoever stood
        // in front of them is not known. ABL's map 148 takes DummyHero (10)
        // out, puts Talan (14) in, and takes the three villagers out one by
        // one, each in a batch of its own: Talan leads, the villagers do not.
        let shrine = map(
            148,
            vec![vec![
                party(PARTY_REMOVE, 10),
                party(PARTY_ADD, 14),
                cmd(WAIT, &[20]),
                party(PARTY_REMOVE, 27),
                cmd(WAIT, &[20]),
                party(PARTY_REMOVE, 28),
                party(PARTY_REMOVE, 29),
            ]],
        );
        let maps = [&shrine];
        let changes = party_changes(
            &maps,
            &everything_compiles(&maps),
            &BTreeMap::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(possible_leaders(&changes, &[10]), [10, 14]);
        // Nor one who joins once the presumed are gone: ABL's debug room's
        // door for Arden (15) takes Arden, Saldra (17) and AG7-17 (18) out,
        // whichever is there, and puts Arden in behind Talan (14), who is
        // not touched. It presumes nothing; Arden does not lead.
        let debug_room = map(
            1000,
            vec![vec![
                party(PARTY_REMOVE, 15),
                party(PARTY_REMOVE, 17),
                party(PARTY_REMOVE, 18),
                party(PARTY_ADD, 15),
            ]],
        );
        let maps = [&debug_room];
        let changes = party_changes(
            &maps,
            &everything_compiles(&maps),
            &BTreeMap::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(possible_leaders(&changes, &[14]), [14]);
        // Nor more actors than fit in a party, who never stood together:
        // ABL's common event 35 takes out each of Lerle's (26) shapes in
        // battle, 36 to 53, and puts her back after each. Talan (14) leads,
        // and she goes behind him.
        let shapes: Vec<Command> = (36..54)
            .flat_map(|shape| [party(PARTY_REMOVE, shape), party(PARTY_ADD, 26)])
            .collect();
        let reset = map(1, vec![shapes]);
        let maps = [&reset];
        let changes = party_changes(
            &maps,
            &everything_compiles(&maps),
            &BTreeMap::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(possible_leaders(&changes, &[14]), [14]);
    }

    #[test]
    fn a_page_that_does_not_compile_adds_no_leader_but_adds_a_member() {
        let one = map(1, vec![vec![party(PARTY_REMOVE, 10), party(PARTY_ADD, 11)]]);
        let scan = Scan {
            maps: vec![ScanMap {
                id: 1,
                ..Default::default()
            }],
            ..Default::default()
        };
        let changes = party_changes(&[&one], &scan, &BTreeMap::new(), &BTreeSet::new()).unwrap();
        assert_eq!(possible_leaders(&changes, &[10]), [10]);
        // The slots screen counts every page, and a repeat once.
        assert_eq!(
            possible_members([&one], &[10, 10], &BTreeMap::new(), &[]),
            [10, 11]
        );
    }

    fn call(common: i32) -> Command {
        cmd(CALL_EVENT, &[CALL_COMMON, common, 0])
    }

    #[test]
    fn a_common_event_a_page_calls_changes_the_party_like_the_page() {
        // The test game's arena, as Chajá found it on 2026-11-29: the
        // team —Kael (7) and Mira (8)— joined from a common event the
        // arena's autostart page called, the hero (1) leaving, and Kael
        // walked undrawn and had no name in the battle's band. Here through
        // two calls: the page calls 3, which calls 4.
        let commons = BTreeMap::from([
            (3, vec![party(PARTY_REMOVE, 1), call(4)]),
            (4, vec![party(PARTY_ADD, 7), party(PARTY_ADD, 8)]),
            // Nobody calls 5: its Bram (20) never leads, but he is a
            // member, as the members count every page.
            (5, vec![party(PARTY_REMOVE, 1), party(PARTY_ADD, 20)]),
        ]);
        let arena = map(37, vec![vec![call(3), cmd(WAIT, &[1])]]);
        let maps = [&arena];
        let changes = party_changes(
            &maps,
            &everything_compiles(&maps),
            &commons,
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(
            changes,
            [vec![vec![
                vec![(PARTY_REMOVE, 1)],
                vec![(PARTY_ADD, 7), (PARTY_ADD, 8)]
            ]]],
            "the call ends a batch, and the calls are walked in place"
        );
        assert_eq!(possible_leaders(&changes, &[1]), [1, 7]);
        assert_eq!(
            possible_members([&arena], &[1], &commons, &[]),
            [1, 7, 8, 20]
        );
        // And without the calls, nothing: the arena's page is only a call.
        let alone = party_changes(
            &maps,
            &everything_compiles(&maps),
            &BTreeMap::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(possible_leaders(&alone, &[1]), [1]);
    }

    #[test]
    fn a_parallel_or_autostart_common_event_is_a_page_of_every_map() {
        // Common 6 runs on whatever map its switch is on in: nobody calls
        // it, and Una (6) leads after it on any of them.
        let commons = BTreeMap::from([(6, vec![party(PARTY_REMOVE, 1), party(PARTY_ADD, 6)])]);
        let meadow = map(1, vec![vec![cmd(WAIT, &[1])]]);
        let maps = [&meadow];
        let scan = everything_compiles(&maps);
        let called = party_changes(&maps, &scan, &commons, &BTreeSet::new()).unwrap();
        assert_eq!(possible_leaders(&called, &[1]), [1]);
        let everywhere = BTreeSet::from([6]);
        let changes = party_changes(&maps, &scan, &commons, &everywhere).unwrap();
        assert_eq!(changes.len(), 2, "the maps' entry and the common events'");
        assert_eq!(possible_leaders(&changes, &[1]), [1, 6]);
    }

    #[test]
    fn a_loop_of_calls_is_walked_once() {
        // 3 puts Kael (7) in and calls 4; 4 takes the hero (1) out and calls
        // 3 back, which a switch would stop in RM2k. Walked once, and cut
        // where it closes: Kael leads, and the walk ends.
        let commons = BTreeMap::from([
            (3, vec![party(PARTY_ADD, 7), call(4)]),
            (4, vec![party(PARTY_REMOVE, 1), call(3)]),
            // And 8 calls itself, with nothing of the party: not walked.
            (8, vec![call(8)]),
        ]);
        assert_eq!(commons_changing_the_party(&commons), BTreeSet::from([3, 4]));
        let page = map(1, vec![vec![call(3), call(8)]]);
        let maps = [&page];
        let changes = party_changes(
            &maps,
            &everything_compiles(&maps),
            &commons,
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(
            changes,
            [vec![vec![vec![(PARTY_ADD, 7)], vec![(PARTY_REMOVE, 1)]]]]
        );
        assert_eq!(possible_leaders(&changes, &[1]), [1, 7]);
        // Called twice in a row is no loop: walked twice.
        let twice = map(1, vec![vec![call(4), call(4)]]);
        let maps = [&twice];
        let changes = party_changes(
            &maps,
            &everything_compiles(&maps),
            &commons,
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(changes[0][0].len(), 4);
    }

    #[test]
    fn a_map_earlier_in_the_directory_does_not_put_its_leader_in_front() {
        // A Blurred Line's opening, which taro found playing on 2026-09-07:
        // at the end of the stairs Core and Manta showed and Kersh (11), the
        // hero of the scene, did not. Map 4 comes first in the directory and
        // its "1 year earlier" page puts Talan (14); with the party dragged
        // from one map to the next, the opening's "puts Kersh" put him
        // behind Talan, he was never a leader, and the hero was drawn
        // without a graphic. Until 2026-11-25 it was that game's
        // `tests/tooling/test_leaders.py`, which asked `rm2k-snes-convert
        // leaders` about its opening.
        let four = map(4, vec![vec![party(PARTY_REMOVE, 10), party(PARTY_ADD, 14)]]);
        let opening = map(1, vec![vec![party(PARTY_REMOVE, 10), party(PARTY_ADD, 11)]]);
        let leaders = |maps: &[&GameMap]| {
            let changes = party_changes(
                maps,
                &everything_compiles(maps),
                &BTreeMap::new(),
                &BTreeSet::new(),
            )
            .unwrap();
            possible_leaders(&changes, &[10])
        };
        let straight = leaders(&[&four, &opening]);
        assert!(
            straight.contains(&11),
            "the opening's hero never leads: {straight:?}"
        );
        // And the directory's order is not the order it is played in, so
        // it cannot decide who gets drawn.
        let reversed: BTreeSet<i32> = leaders(&[&opening, &four]).into_iter().collect();
        assert_eq!(straight.into_iter().collect::<BTreeSet<_>>(), reversed);
    }

    #[test]
    fn rain_and_items_are_swept_over_every_page_and_the_test_pages() {
        let one = map(
            1,
            vec![vec![
                cmd(CHANGE_ITEMS, &[0, 0, 7, 0, 1]),
                cmd(OPEN_SHOP, &[0, 0, 0, 0, 3, 450, 451]),
                // Equipping 11 puts it where the menu shows it, and taking
                // it off again puts it in the inventory; the unequipping
                // one names slot 4, not an item.
                cmd(CHANGE_EQUIPMENT, &[1, 1, 0, 0, 11]),
                cmd(CHANGE_EQUIPMENT, &[1, 1, 1, 4]),
            ]],
        );
        let none = BTreeMap::new();
        assert!(!has_rain(sweep(&[&one], &none, &[])));
        assert!(has_rain(sweep(
            &[&one],
            &none,
            &[cmd(WEATHER_EFFECTS, &[WEATHER_RAIN, 2])]
        )));
        // 451 is in, past A Blurred Line's 450, which until 2026-12-15 was
        // every game's inventory; and 5 is not in the database —RM2k shows
        // nothing for it—, like the weapon an actor starts with in a game
        // that deleted it.
        let mut db = Database::default();
        for i in [3, 4, 7, 9, 11, 450, 451] {
            db.items.insert(i, Default::default());
        }
        db.actors.insert(1, Default::default());
        db.actors.get_mut(&1).unwrap().initial_equipment.weapon_id = 5;
        assert_eq!(
            possible_items([&one], &[1], &db, &[cmd(CHANGE_ITEMS, &[0, 0, 9, 0, 1])]),
            [3, 7, 9, 11, 450, 451]
        );
    }

    #[test]
    fn a_sandstorm_reaches_where_it_is_carried_and_not_the_map_it_starts_on_and_leaves() {
        // 1 starts it and jumps to 2, which goes on to 3; 3 stops it and
        // jumps to 4; 5 starts it and stays.
        let maps = [
            map(
                1,
                vec![vec![
                    cmd(WEATHER_EFFECTS, &[WEATHER_SAND, 2]),
                    cmd(TELEPORT, &[2, 0, 0, 0]),
                ]],
            ),
            map(2, vec![vec![cmd(TELEPORT, &[3, 0, 0, 0])]]),
            map(
                3,
                vec![vec![
                    cmd(WEATHER_EFFECTS, &[0, 1]),
                    cmd(TELEPORT, &[4, 0, 0, 0]),
                ]],
            ),
            map(4, vec![vec![cmd(TELEPORT, &[1, 0, 0, 0])]]),
            map(5, vec![vec![cmd(WEATHER_EFFECTS, &[WEATHER_SAND, 0])]]),
        ];
        let refs: Vec<&GameMap> = maps.iter().collect();
        let reach = sandstorm_reach(&refs, &everything_compiles(&refs), &BTreeMap::new()).unwrap();
        assert_eq!(reach, BTreeSet::from([2, 3, 5]));
    }

    #[test]
    fn a_map_the_weather_is_stopped_on_before_the_screen_comes_back_is_not_reached() {
        // The room 1 rains and stays. Its door to 2 stops the rain behind the
        // erased screen; the one to 3 shows the screen and stops it then; and
        // the one to 4, which leaves the screen erased, does not stop it.
        let door = |to: i32, after: &[Command]| {
            let mut page = vec![cmd(ERASE_SCREEN, &[0]), cmd(TELEPORT, &[to, 0, 0, 0])];
            page.extend_from_slice(after);
            page
        };
        let stop = cmd(WEATHER_EFFECTS, &[0, 1]);
        let show = cmd(SHOW_SCREEN, &[0]);
        let maps = [
            map(
                1,
                vec![
                    vec![cmd(WEATHER_EFFECTS, &[WEATHER_RAIN, 2])],
                    door(2, &[stop.clone(), show.clone()]),
                    door(3, &[show, stop]),
                    door(4, &[]),
                ],
            ),
            map(2, vec![vec![cmd(TELEPORT, &[5, 0, 0, 0])]]),
            map(3, vec![vec![]]),
            map(4, vec![vec![]]),
            map(5, vec![vec![]]),
        ];
        let refs: Vec<&GameMap> = maps.iter().collect();
        let scan = everything_compiles(&refs);
        assert_eq!(
            rain_reach(&refs, &scan, &BTreeMap::new(), &[]).unwrap(),
            BTreeSet::from([1, 3, 4])
        );
    }

    #[test]
    fn the_rain_reaches_as_the_sandstorm_does_and_everywhere_from_a_common_event() {
        // 1 sets rain and jumps to 2; 3 never sees it; 4 starts a sandstorm.
        let maps = [
            map(
                1,
                vec![vec![
                    cmd(WEATHER_EFFECTS, &[WEATHER_RAIN, 2]),
                    cmd(TELEPORT, &[2, 0, 0, 0]),
                ]],
            ),
            map(2, vec![vec![]]),
            map(3, vec![vec![]]),
            map(4, vec![vec![cmd(WEATHER_EFFECTS, &[WEATHER_SAND, 0])]]),
        ];
        let refs: Vec<&GameMap> = maps.iter().collect();
        let scan = everything_compiles(&refs);
        let none = BTreeMap::new();
        assert_eq!(
            rain_reach(&refs, &scan, &none, &[]).unwrap(),
            BTreeSet::from([2])
        );
        let common = BTreeMap::from([(7, vec![cmd(WEATHER_EFFECTS, &[WEATHER_RAIN, 0])])]);
        assert_eq!(
            rain_reach(&refs, &scan, &common, &[]).unwrap(),
            BTreeSet::from([1, 2, 3, 4])
        );
    }

    /// Rain a common event alone sets: the cartridge carries the drops, as
    /// for a sandstorm.
    #[test]
    fn rain_only_a_common_event_sets_is_rain() {
        let none = BTreeMap::new();
        let dry = map(1, vec![vec![cmd(WEATHER_EFFECTS, &[WEATHER_SAND, 2])]]);
        assert!(!has_rain(sweep(&[&dry], &none, &[])));
        let common = BTreeMap::from([(7, vec![cmd(WEATHER_EFFECTS, &[WEATHER_RAIN, 1])])]);
        assert!(has_rain(sweep(&[&dry], &common, &[])));
    }

    #[test]
    fn a_sandstorm_is_swept_over_the_maps_the_common_events_and_the_test_pages() {
        let none = BTreeMap::new();
        let rain = map(1, vec![vec![cmd(WEATHER_EFFECTS, &[WEATHER_RAIN, 2])]]);
        assert!(!has_sandstorm(sweep(&[&rain], &none, &[])));
        let storm = map(2, vec![vec![cmd(WEATHER_EFFECTS, &[WEATHER_SAND, 2])]]);
        assert!(has_sandstorm(sweep(&[&rain, &storm], &none, &[])));
        assert!(!has_sandstorm(
            sweep(&[&rain, &storm], &none, &[]).without_maps()
        ));
        let common = BTreeMap::from([(7, vec![cmd(WEATHER_EFFECTS, &[WEATHER_SAND, 0])])]);
        assert!(has_sandstorm(sweep(&[&rain], &common, &[])));
        assert!(has_sandstorm(sweep(&[&rain], &common, &[]).without_maps()));
        assert!(has_sandstorm(sweep(
            &[&rain],
            &none,
            &[cmd(WEATHER_EFFECTS, &[WEATHER_SAND, 1])]
        )));
    }

    #[test]
    fn a_graphic_only_others_are_given_is_not_the_heros() {
        let dress = |actor: i32, charset: &str, index: i32| Command {
            string: charset.to_string(),
            ..cmd(CHANGE_SPRITE_ASSOCIATION, &[actor, index, 0])
        };
        let none = BTreeMap::new();
        let field = map(1, vec![vec![dress(1, "Mask", 0), dress(2, "Coat", 3)]]);
        let common = BTreeMap::from([(4, vec![dress(3, "Mask", 0), dress(3, "Cape", 1)])]);
        // Actor 1 leads: the mask is his, whoever else wears it too.
        let others = others_dressed(sweep(&[&field], &common, &[]), &[1]);
        assert_eq!(
            others,
            BTreeSet::from([("Cape".to_string(), 1), ("Coat".to_string(), 3)])
        );
        // A test page dressing actor 2, who leads there too.
        let others = others_dressed(sweep(&[&field], &none, &[dress(2, "Coat", 3)]), &[1, 2]);
        assert!(others.is_empty(), "{others:?}");
    }

    /// The parameters of a start that shows the timer, as the game stores
    /// them: the operation, two of the seconds' that a start does not
    /// read, whether it shows and whether it goes on in battle.
    const SHOWN: &[i32] = &[TIMER_START, 0, 0, 1, 0];
    /// And of one that does not.
    const HIDDEN: &[i32] = &[TIMER_START, 0, 3, 0, 0];

    #[test]
    fn a_timer_started_hidden_asks_for_no_digits() {
        // Map 1 starts it hidden and goes to 2: neither draws it. Map 3
        // shows it and goes to 4, whose page hides it and goes to 5.
        let one = map(
            1,
            vec![vec![
                cmd(TIMER_OPERATION, HIDDEN),
                cmd(TELEPORT, &[2, 0, 0]),
            ]],
        );
        let three = map(
            3,
            vec![vec![cmd(TIMER_OPERATION, SHOWN), cmd(TELEPORT, &[4, 0, 0])]],
        );
        let four = map(
            4,
            vec![vec![
                cmd(TIMER_OPERATION, HIDDEN),
                cmd(TELEPORT, &[5, 0, 0]),
            ]],
        );
        let (two, five) = (map(2, vec![]), map(5, vec![]));
        let maps = [&one, &two, &three, &four, &five];
        let reach = timer_reach(
            &maps,
            &everything_compiles(&maps),
            &BTreeMap::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(reach, BTreeSet::from([3, 4]));
    }

    #[test]
    fn the_timer_reaches_the_maps_a_teleport_takes_it_to_until_it_stops() {
        // Map 1 starts it and goes to 2; 2 goes to 3 and stops it there, so
        // 3 is reached and 4 is not; 3 starts it again and goes to 5, which
        // the game says never runs it.
        let one = map(
            1,
            vec![vec![cmd(TIMER_OPERATION, SHOWN), cmd(TELEPORT, &[2, 0, 0])]],
        );
        let two = map(
            2,
            vec![vec![
                cmd(TELEPORT, &[3, 0, 0]),
                cmd(TIMER_OPERATION, &[TIMER_STOP]),
                cmd(TELEPORT, &[4, 0, 0]),
            ]],
        );
        let three = map(
            3,
            vec![vec![cmd(TIMER_OPERATION, SHOWN), cmd(TELEPORT, &[5, 0, 0])]],
        );
        let four = map(4, vec![]);
        let five = map(5, vec![]);
        let maps = [&one, &two, &three, &four, &five];
        let scan = everything_compiles(&maps);
        let reach = timer_reach(
            &maps,
            &scan,
            &BTreeMap::new(),
            &BTreeSet::from([5]),
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(reach, BTreeSet::from([1, 2, 3]));
    }

    /// A switch goes with every teleport but the ones after it is turned off,
    /// on the way that turns it off.
    #[test]
    fn a_switch_reaches_every_map_it_may_be_carried_to() {
        let set = |n: i32, op: i32| cmd(CONTROL_SWITCHES, &[0, n, n, op]);
        let to = |m: i32| cmd(TELEPORT, &[m, 0, 0]);
        let inside = |c: Command| Command { indent: 1, ..c };
        let one = map(1, vec![vec![set(43, 0), to(2)]]);
        // Off in a branch: not carried to 3 inside it, and to 4 after it.
        let two = map(
            2,
            vec![vec![
                cmd(COND_BRANCH, &[0, 9, 0]),
                inside(set(43, 1)),
                inside(to(3)),
                to(4),
            ]],
        );
        // Off for good: 5 is not reached. A label may be jumped to from before.
        let four = map(
            4,
            vec![
                vec![set(43, 1), to(5)],
                vec![set(43, 1), cmd(LABEL, &[1]), to(6)],
                vec![cmd(CALL_EVENT, &[0, 8, 0]), to(7)],
                vec![cmd(RECALL_TO_LOCATION, &[1, 2, 3])],
            ],
        );
        // A place written down on 9, where 4 may go back to.
        let nine = map(9, vec![vec![cmd(MEMORIZE_LOCATION, &[1, 2, 3])]]);
        let others: Vec<GameMap> = [3, 5, 6, 7].iter().map(|&m| map(m, vec![])).collect();
        let mut maps = vec![&one, &two, &four, &nine];
        maps.extend(&others);
        // The common event it calls turns off another one.
        let common = BTreeMap::from([(8, vec![set(44, 1)])]);
        let scan = everything_compiles(&maps);
        let reach = |s: i32| switch_reach(&maps, &scan, &common, &BTreeSet::from([s])).unwrap();
        assert_eq!(reach(43), BTreeSet::from([1, 2, 4, 6, 7, 9]));
        assert!(reach(44).is_empty());
    }

    #[test]
    fn a_map_the_timer_stays_in_is_reached_and_not_left() {
        // Map 1 starts it and goes to 2, a hub: 2 is reached, and its page
        // that goes on to 3 does not carry it, unless it starts it itself,
        // as the one that goes to 4 does.
        let one = map(
            1,
            vec![vec![cmd(TIMER_OPERATION, SHOWN), cmd(TELEPORT, &[2, 0, 0])]],
        );
        let two = map(
            2,
            vec![
                vec![cmd(TELEPORT, &[3, 0, 0])],
                vec![cmd(TIMER_OPERATION, SHOWN), cmd(TELEPORT, &[4, 0, 0])],
            ],
        );
        let (three, four) = (map(3, vec![]), map(4, vec![]));
        let maps = [&one, &two, &three, &four];
        let scan = everything_compiles(&maps);
        let reach = timer_reach(
            &maps,
            &scan,
            &BTreeMap::new(),
            &BTreeSet::new(),
            &BTreeSet::from([2]),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(reach, BTreeSet::from([1, 2, 4]));
    }

    #[test]
    fn a_counter_asks_for_the_digits_where_it_is_called() {
        let one = map(1, vec![vec![cmd(CALL_EVENT, &[CALL_COMMON, 7])]]);
        let maps = [&one];
        let reach = timer_reach(
            &maps,
            &everything_compiles(&maps),
            &BTreeMap::new(),
            &BTreeSet::new(),
            &BTreeSet::new(),
            &BTreeSet::from([7]),
        )
        .unwrap();
        assert_eq!(reach, BTreeSet::from([1]));
    }
}
