//! The boxes a game shows with the message window transparent, over the map.
//!
//! RM2k writes such a box's letters straight over what is there. On the
//! console the letters are BG2's, and on a map whose panorama is BG2 too
//! there is no panorama under them: each letter's cell is black. taro's, on
//! 2026-12-24: the map and its panorama as one picture where they can be,
//! and where there is no way out a box with its background, said in the
//! build's log. This finds the boxes, with the page and the line of each;
//! which of them the panorama can be behind, and what is done about it, the
//! map's conversion says: `text_over_the_panorama` in Wally.
//!
//! What a box looks like is what the commands before it left, so each page
//! is walked with the common events it calls inside it, every branch on its
//! own and both ways after it: what may be is noted. **And from page to
//! page**: `MessageOptions` lasts until the next one, and A Blurred Line's
//! memory takes the background away on one map and speaks on the next two.
//! So a map's pages start as the game does and as any page that ends there
//! leaves it, round and round until nothing new comes. A `RecallToLocation`
//! is taken to bring the hero back to the page's own map, which is what a
//! page that leaves and comes back does; and what a troop's pages leave is
//! not looked at.
//!
//! **A choice and a number are found too, and told apart**, with the message
//! they go under: the map's layer above is arranged for them, and that is
//! all —[`Bare::asks`]—.
//!
//! **Not a box**: one in a frame drawn with the game's pictures, which is a
//! window by the time this looks —see [`crate::message_frames`]—; one with
//! a face, which draws the window's background —see "What faces do not
//! model" in the book—; and **one over a screen tinted black**, where the
//! black under the letters is the map's too. Only the plain case of that:
//! the tint waited for, or at once, or as many tenths of `Wait` after it.

use crate::game::{Command, GameMap};
use rm2k_snes_events::codes::*;
use rm2k_snes_events::game::{frame_of, FRAME_PREFIX};
use std::collections::{BTreeMap, BTreeSet};

/// How many calls deep a page is followed: one that calls itself ends.
const DEPTH: usize = 16;

/// A box with no background, and where its command is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bare {
    /// The event and its page, from 1, whose walk shows it; `None` for a
    /// common event nothing called.
    pub page: Option<(i32, i32)>,
    /// The map the page is on, which a `Teleport` before the box may have
    /// left; 0 for a common event's.
    pub from: i32,
    /// The common event the command is in, if it is in one.
    pub common: Option<i32>,
    /// The command's line in its list, from 1.
    pub line: usize,
    /// What `MessageOptions` asks: 0 the top, 1 the middle, 2 the bottom;
    /// and whether it moves out of the hero's way.
    pub position: u8,
    pub dodges: bool,
    /// How many lines it writes, and how many characters its longest has,
    /// escapes too.
    pub lines: usize,
    pub longest: usize,
    /// Whether the page may have panned the camera away from the hero.
    pub panned: bool,
    /// Whether it is so only if a page before left the window without its
    /// background.
    pub inherited: bool,
    /// Whether it is a choice or a number, alone or under its question: the
    /// console gives those no background —Hornero's, 2026-12-24—.
    pub asks: bool,
}

impl Bare {
    /// What Wally is asked of it. `beside`, whether the cartridge's window
    /// carries what BG2 shows beside the letters: `Text::of` in
    /// rm2k-snes-mapdata's `layer_text.rs`.
    pub fn asked(&self, beside: bool) -> wally::request::TextBox {
        wally::request::TextBox {
            position: self.position,
            dodges: self.dodges,
            lines: self.lines,
            longest: if beside { self.longest } else { usize::MAX },
            panned: self.panned,
            elsewhere: self.elsewhere(),
        }
    }

    /// Whether it may never be on the map: `TextBox::elsewhere` in Wally.
    pub fn elsewhere(&self) -> bool {
        self.inherited || self.page.is_none()
    }

    /// The list it is in, for the log of `map`.
    pub fn place(&self, map: i32) -> String {
        let page = match self.page {
            Some((event, page)) if self.from == map => format!("event {event}, page {page}"),
            Some((event, page)) => format!("map {}, event {event}, page {page}", self.from),
            None => String::new(),
        };
        match self.common {
            None => page,
            Some(id) if page.is_empty() => format!("common event {id}"),
            Some(id) => format!("{page}, common event {id}"),
        }
    }
}

/// What decides how a box looks.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct State {
    /// The map the hero is on.
    map: i32,
    bare: bool,
    position: u8,
    dodges: bool,
    /// The position the frame that is up is at.
    frame: Option<u8>,
    face: bool,
    dark: Dark,
    panned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Dark {
    No,
    /// On its way to black, this many tenths of a second more.
    In(i32),
    Yes,
}

type States = BTreeSet<State>;

/// The window as the game starts, on map `map`.
fn fresh(map: i32) -> State {
    State {
        map,
        bare: false,
        position: 2,
        dodges: true,
        frame: None,
        face: false,
        dark: Dark::No,
        panned: false,
    }
}

/// A list that starts on its own, and what it is.
struct Start<'a> {
    page: Option<(i32, i32)>,
    common: Option<i32>,
    commands: &'a [Command],
}

/// Each map's boxes: its pages', the ones pages of other maps show after a
/// `Teleport` into it, and those of the common events that start on their
/// own, `running`, and of the test pages, `cases`, by the map each is on.
/// Only the maps with some.
pub fn find(
    maps: &[&GameMap],
    cases: &[(i32, Vec<Command>)],
    common_events: &BTreeMap<i32, Vec<Command>>,
    running: &BTreeSet<i32>,
) -> BTreeMap<i32, Vec<Bare>> {
    let mut lists: BTreeMap<i32, Vec<Start>> = BTreeMap::new();
    for map in maps {
        let pages = map.events.iter().flat_map(|event| {
            event.pages.iter().map(|page| Start {
                page: Some((event.id, page.id)),
                common: None,
                commands: &page.commands,
            })
        });
        let commons = running.iter().filter_map(|id| {
            Some(Start {
                page: None,
                common: Some(*id),
                commands: common_events.get(id)?,
            })
        });
        lists.insert(map.id, pages.chain(commons).collect());
    }
    for (map, commands) in cases {
        lists.entry(*map).or_default().push(Start {
            page: None,
            common: None,
            commands,
        });
    }
    let mut out: BTreeMap<i32, BTreeSet<Bare>> = BTreeMap::new();
    // As the game starts, every map: what those show is the page's own.
    // What each leaves is what the pages of the map it ends on may find.
    let mut left: BTreeMap<i32, States> = BTreeMap::new();
    let mut waiting: BTreeSet<i32> = BTreeSet::new();
    let mut walk = |map: i32, now: States, inherited: bool| -> States {
        let mut ends = States::new();
        for start in &lists[&map] {
            let mut walk = Walk {
                common_events,
                from: map,
                page: start.page,
                inherited,
                found: BTreeSet::new(),
                ends: States::new(),
                followed: BTreeMap::new(),
            };
            let end = walk.list(start.common, start.commands, now.clone(), 0);
            ends.extend(end.into_iter().chain(walk.ends).map(over));
            for (on, bare) in walk.found {
                let all = out.entry(on).or_default();
                let own = Bare {
                    inherited: false,
                    ..bare.clone()
                };
                if !all.contains(&own) {
                    all.insert(bare);
                }
            }
        }
        ends
    };
    let keep = |ends: States, waiting: &mut BTreeSet<i32>, left: &mut BTreeMap<i32, States>| {
        for s in ends {
            let map = s.map;
            if s != fresh(map) && lists.contains_key(&map) && left.entry(map).or_default().insert(s)
            {
                waiting.insert(map);
            }
        }
    };
    for &map in lists.keys() {
        let ends = walk(map, States::from([fresh(map)]), false);
        keep(ends, &mut waiting, &mut left);
    }
    while let Some(map) = waiting.pop_first() {
        let ends = walk(map, left[&map].clone(), true);
        keep(ends, &mut waiting, &mut left);
    }
    out.into_iter()
        .filter(|(id, _)| lists.contains_key(id))
        .map(|(id, all)| (id, all.into_iter().collect()))
        .collect()
}

/// What is left of a state once its page is over: the camera is the
/// hero's again, and a tint still on its way is not black yet.
fn over(s: State) -> State {
    State {
        panned: false,
        dark: match s.dark {
            Dark::Yes => Dark::Yes,
            _ => Dark::No,
        },
        ..s
    }
}

struct Walk<'a> {
    common_events: &'a BTreeMap<i32, Vec<Command>>,
    from: i32,
    page: Option<(i32, i32)>,
    inherited: bool,
    found: BTreeSet<(i32, Bare)>,
    /// What an `EndEventProcessing` leaves.
    ends: States,
    /// What each call already followed left: a game whose common events
    /// call each other is walked forever without it, as in
    /// `message_frames`.
    followed: BTreeMap<(i32, States), States>,
}

/// A command with bodies, open: its indent, the states it started with and
/// what each body that ended left.
struct Open {
    indent: i32,
    before: States,
    left: States,
    /// Whether one of its bodies always runs: an `ElseBranch`, or a
    /// question's answers.
    always: bool,
}

impl Walk<'_> {
    fn list(
        &mut self,
        common: Option<i32>,
        commands: &[Command],
        now: States,
        depth: usize,
    ) -> States {
        // A jump or a turn of a loop comes back with what some command
        // further down left: walked again, with whatever any of them did,
        // until a turn leaves nothing that was not there. It ends: each turn
        // but the last finds a state more, and there are only so many, since
        // all a command does is set a field to one of its own values or count
        // a tint down.
        let returns = commands.iter().any(|c| matches!(c.code, LABEL | LOOP));
        let mut back = States::new();
        loop {
            let (left, ever) = self.once(common, commands, now.clone(), &back, depth);
            if !returns || ever == back {
                return left;
            }
            back = ever;
        }
    }

    /// The list from its first command to its last, `back` being what a
    /// jump to a label, or a loop, can bring there. What it leaves, and
    /// everything that was on the way.
    fn once(
        &mut self,
        common: Option<i32>,
        commands: &[Command],
        mut now: States,
        back: &States,
        depth: usize,
    ) -> (States, States) {
        let mut open: Vec<Open> = Vec::new();
        let mut ever = now.clone();
        for (i, c) in commands.iter().enumerate() {
            let p = |k: usize| c.parameters.get(k).copied().unwrap_or(0);
            match c.code {
                COND_BRANCH | SHOW_CHOICE | ENEMY_ENCOUNTER | OPEN_SHOP | SHOW_INN => {
                    if c.code == SHOW_CHOICE {
                        self.shows(common, commands, i, &now);
                    }
                    open.push(Open {
                        indent: c.indent,
                        before: now.clone(),
                        left: States::new(),
                        always: false,
                    });
                }
                COND_ELSE | SHOW_CHOICE_OPTION | VICTORY_HANDLER | ESCAPE_HANDLER
                | DEFEAT_HANDLER | SHOP_TRANSACTION | SHOP_NO_TRANSACTION | INN_STAY
                | INN_NO_STAY => {
                    open.retain(|o| o.indent <= c.indent);
                    if let Some(o) = open.last_mut().filter(|o| o.indent == c.indent) {
                        // What is there before the first answer is the
                        // question's own, which is no body.
                        if c.code == COND_ELSE || o.always {
                            o.left.append(&mut now);
                        }
                        o.always = true;
                        now = o.before.clone();
                    }
                }
                COND_END | SHOW_CHOICE_END | END_BATTLE | SHOP_END | INN_END => {
                    open.retain(|o| o.indent <= c.indent);
                    if let Some(o) = open.pop_if(|o| o.indent == c.indent) {
                        now.extend(o.left);
                        if !o.always {
                            now.extend(o.before);
                        }
                    }
                }
                LABEL | LOOP | END_LOOP => now.extend(back.iter().cloned()),
                CALL_EVENT if p(0) == 0 && depth < DEPTH => {
                    if let Some(body) = self.common_events.get(&p(1)) {
                        let key = (p(1), now.clone());
                        now = match self.followed.get(&key) {
                            Some(left) => left.clone(),
                            None => {
                                let left = self.list(Some(p(1)), body, now, depth + 1);
                                self.followed.insert(key, left.clone());
                                left
                            }
                        };
                    }
                }
                END_EVENT_PROCESSING => self.ends.extend(now.iter().cloned()),
                SHOW_MESSAGE | INPUT_NUMBER => self.shows(common, commands, i, &now),
                _ => {
                    if CHANGES.contains(&c.code) {
                        now = now.into_iter().map(|s| after(s, c, self.from)).collect();
                    }
                }
            }
            ever.extend(now.iter().cloned());
        }
        (now, ever)
    }

    /// The box command `i` opens, in each state it may find.
    fn shows(&mut self, common: Option<i32>, commands: &[Command], i: usize, now: &States) {
        let more = commands[i + 1..]
            .iter()
            .take_while(|c| c.code == SHOW_MESSAGE_2);
        let all: Vec<usize> = std::iter::once(&commands[i])
            .chain(more)
            .map(|c| c.string.chars().count())
            .collect();
        let (lines, longest) = (all.len(), all.into_iter().max().unwrap_or(0));
        // With nothing written there is nothing under the letters: a picture
        // is up, and it only waits for the key.
        if longest == 0 && commands[i].code == SHOW_MESSAGE {
            return;
        }
        let asks = commands[i].code != SHOW_MESSAGE || takes_what_follows(commands, i + lines);
        for s in now {
            if !s.bare || s.face || s.frame == Some(s.position) || s.dark == Dark::Yes {
                continue;
            }
            self.found.insert((
                s.map,
                Bare {
                    page: self.page,
                    from: self.from,
                    common,
                    line: i + 1,
                    position: s.position,
                    dodges: s.dodges,
                    lines,
                    longest,
                    panned: s.panned,
                    inherited: self.inherited,
                    asks,
                },
            ));
        }
    }
}

/// Whether the message whose lines end before command `i` has in its own box
/// the choice or the number that is there: RPG_RT's `CommandShowMessage`, as
/// `questions` in rm2k-snes-events reads it. A choice whose options do not
/// fit under the message is a box of its own.
fn takes_what_follows(commands: &[Command], i: usize) -> bool {
    const LINES: usize = 4;
    let taken = commands[..i]
        .iter()
        .rev()
        .take_while(|c| c.code == SHOW_MESSAGE_2)
        .count()
        + 1;
    let Some(next) = commands.get(i) else {
        return false;
    };
    let needs = match next.code {
        INPUT_NUMBER => 1,
        SHOW_CHOICE => commands[i..]
            .iter()
            .take_while(|c| c.code != SHOW_CHOICE_END || c.indent != next.indent)
            .filter(|c| c.code == SHOW_CHOICE_OPTION && c.indent == next.indent)
            // The fifth is the cancel branch, which is not shown.
            .filter(|c| c.parameters.first().is_none_or(|&n| n < LINES as i32))
            .count(),
        _ => return false,
    };
    taken + needs <= LINES
}

/// The commands [`after`] reads.
const CHANGES: [i32; 8] = [
    MESSAGE_OPTIONS,
    CHANGE_FACE_GRAPHIC,
    CHANGE_SYSTEM_GRAPHICS,
    TINT_SCREEN,
    WAIT,
    PAN_SCREEN,
    TELEPORT,
    RECALL_TO_LOCATION,
];

/// The state after command `c` of a page of map `from`.
fn after(mut s: State, c: &Command, from: i32) -> State {
    let p = |k: usize| c.parameters.get(k).copied().unwrap_or(0);
    match c.code {
        MESSAGE_OPTIONS => {
            s.bare = p(0) != 0;
            s.position = p(1).clamp(0, 2) as u8;
            s.dodges = p(2) != 0;
        }
        CHANGE_FACE_GRAPHIC => s.face = !c.string.is_empty(),
        CHANGE_SYSTEM_GRAPHICS if c.string.starts_with(FRAME_PREFIX) => {
            s.frame = frame_of(&c.string).map(|(_, position)| position);
        }
        TINT_SCREEN => {
            let black = p(0) == 0 && p(1) == 0 && p(2) == 0;
            let (tenths, waits) = (p(4), p(5) != 0);
            s.dark = match (black, waits || tenths <= 0) {
                (false, _) => Dark::No,
                (true, true) => Dark::Yes,
                (true, false) => Dark::In(tenths),
            };
        }
        WAIT => {
            if let Dark::In(left) = s.dark {
                s.dark = if p(0) >= left {
                    Dark::Yes
                } else {
                    Dark::In(left - p(0))
                };
            }
        }
        PAN_SCREEN => s.panned = true,
        // The pictures go with the map, and the camera is the hero's again.
        TELEPORT | RECALL_TO_LOCATION => {
            s.map = if c.code == TELEPORT { p(0) } else { from };
            s.panned = false;
            s.frame = None;
        }
        _ => {}
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Event, Page};

    fn c(code: i32, indent: i32, parameters: &[i32], string: &str) -> Command {
        Command {
            code,
            indent,
            string: string.to_string(),
            parameters: parameters.to_vec(),
        }
    }

    fn say(indent: i32) -> Command {
        c(SHOW_MESSAGE, indent, &[], "hello")
    }

    fn bare(indent: i32) -> Command {
        c(MESSAGE_OPTIONS, indent, &[1, 1, 0, 0], "")
    }

    fn map(id: i32, commands: Vec<Command>) -> GameMap {
        let page = Page {
            id: 1,
            character_name: String::new(),
            dump_name: String::new(),
            character_index: 0,
            direction: 0,
            pattern: 0,
            layer: 0,
            animation_type: 0,
            translucent: false,
            trigger: 0,
            commands,
            switches_off: Vec::new(),
            switches_on: Vec::new(),
        };
        GameMap {
            id,
            chipset_id: 1,
            width: 20,
            height: 15,
            scroll_type: 0,
            events: vec![Event {
                id: 3,
                x: 0,
                y: 0,
                pages: vec![page],
            }],
            twins: Vec::new(),
        }
    }

    /// The lines of each map's boxes.
    fn lines(
        maps: &[GameMap],
        commons: &[(i32, Vec<Command>)],
        running: &[i32],
    ) -> Vec<(i32, Vec<usize>)> {
        let maps: Vec<&GameMap> = maps.iter().collect();
        find(
            &maps,
            &[],
            &commons.iter().cloned().collect(),
            &running.iter().copied().collect(),
        )
        .into_iter()
        .map(|(id, all)| (id, all.iter().map(|b| b.line).collect()))
        .collect()
    }

    /// The ones a page shows by what it does itself.
    fn of_page(commands: Vec<Command>) -> Vec<usize> {
        let map = map(1, commands);
        let found = find(&[&map], &[], &BTreeMap::new(), &BTreeSet::new());
        let all = found.get(&1).into_iter().flatten();
        all.filter(|b| !b.inherited).map(|b| b.line).collect()
    }

    #[test]
    fn a_box_is_bare_from_the_command_to_the_next() {
        let with = c(MESSAGE_OPTIONS, 0, &[0, 2, 0, 0], "");
        assert_eq!(of_page(vec![say(0), bare(0), say(0), with, say(0)]), [3]);
    }

    #[test]
    fn one_that_writes_nothing_is_not() {
        let silent = c(SHOW_MESSAGE, 0, &[], "");
        assert_eq!(of_page(vec![bare(0), silent.clone(), say(0)]), [3]);
        let below = c(SHOW_MESSAGE_2, 0, &[], "hello");
        assert_eq!(of_page(vec![bare(0), silent, below]), [2]);
    }

    #[test]
    fn one_over_a_screen_that_is_black_is_not() {
        let tint = |tenths, waits| c(TINT_SCREEN, 0, &[0, 0, 0, 100, tenths, waits], "");
        let wait = |tenths| c(WAIT, 0, &[tenths], "");
        // Waited for, at once, and with as much wait after it.
        assert_eq!(of_page(vec![bare(0), tint(10, 1), say(0)]), [0; 0]);
        assert_eq!(of_page(vec![bare(0), tint(0, 0), say(0)]), [0; 0]);
        let after = vec![bare(0), tint(10, 0), wait(5), wait(5), say(0)];
        assert_eq!(of_page(after), [0; 0]);
        // Still on its way, and back again.
        assert_eq!(of_page(vec![bare(0), tint(10, 0), wait(5), say(0)]), [4]);
        let back = c(TINT_SCREEN, 0, &[100, 100, 100, 100, 0, 0], "");
        assert_eq!(of_page(vec![bare(0), tint(0, 0), back, say(0)]), [4]);
    }

    #[test]
    fn after_a_branch_it_is_what_either_way_left() {
        let branch = |body: Vec<Command>, or: Option<Vec<Command>>| {
            let mut all = vec![c(COND_BRANCH, 0, &[], "")];
            all.extend(body);
            if let Some(or) = or {
                all.push(c(COND_ELSE, 0, &[], ""));
                all.extend(or);
            }
            all.push(c(COND_END, 0, &[], ""));
            all.push(say(0));
            all
        };
        assert_eq!(of_page(branch(vec![bare(1)], None)), [4]);
        // The else does not see what the body did.
        assert_eq!(of_page(branch(vec![bare(1)], Some(vec![say(1)]))), [6]);
        // Dark on one side alone is not dark.
        let mut one = vec![bare(0)];
        one.extend(branch(
            vec![c(TINT_SCREEN, 1, &[0, 0, 0, 100, 0, 0], "")],
            None,
        ));
        assert_eq!(of_page(one), [5]);
    }

    #[test]
    fn a_choice_asks_with_the_message_it_goes_under() {
        let options = |n: i32| {
            let mut all = vec![c(SHOW_CHOICE, 0, &[0], "")];
            all.extend((0..n).map(|k| c(SHOW_CHOICE_OPTION, 0, &[k], "")));
            all.push(c(SHOW_CHOICE_END, 0, &[], ""));
            all
        };
        let asked = |lines: usize, next: Vec<Command>| -> Vec<(usize, bool)> {
            let mut page = vec![bare(0), say(0)];
            page.extend((1..lines).map(|_| c(SHOW_MESSAGE_2, 0, &[], "more")));
            page.extend(next);
            let map = map(1, page);
            let found = find(&[&map], &[], &BTreeMap::new(), &BTreeSet::new());
            let all = found[&1].iter().filter(|b| !b.inherited);
            all.map(|b| (b.line, b.asks)).collect()
        };
        assert_eq!(asked(2, options(2)), [(2, true), (4, true)]);
        // The options do not fit: two boxes.
        assert_eq!(asked(3, options(2)), [(2, false), (5, true)]);
        let number = || vec![c(INPUT_NUMBER, 0, &[3, 1], "")];
        assert_eq!(asked(3, number()), [(2, true), (5, true)]);
        assert_eq!(asked(4, number()), [(2, false), (6, true)]);
    }

    #[test]
    fn a_loop_comes_back_with_what_it_left() {
        let page = vec![
            c(LOOP, 0, &[], ""),
            say(1),
            bare(1),
            c(END_LOOP, 0, &[], ""),
        ];
        // The first time it has its background, and the second it does not.
        assert_eq!(of_page(page), [2]);
        let page = vec![
            bare(0),
            c(LABEL, 0, &[1], ""),
            say(0),
            c(MESSAGE_OPTIONS, 0, &[0, 0, 0, 0], ""),
            c(JUMP_TO_LABEL, 0, &[1], ""),
        ];
        assert_eq!(of_page(page), [3]);
    }

    /// Each turn takes one answer, so what the box looks like after all of
    /// them takes as many turns as there are, and one more to be shown.
    /// Until 2026-12-25 a list was walked twice and no more.
    #[test]
    fn a_loop_is_walked_until_nothing_new_comes() {
        let face = |indent, name| c(CHANGE_FACE_GRAPHIC, indent, &[0, 0, 0], name);
        let frame = |indent, what: &str| {
            let name = format!("{FRAME_PREFIX}{what}");
            c(CHANGE_SYSTEM_GRAPHICS, indent, &[], &name)
        };
        // Its background goes in one turn and the face in another.
        let two = vec![
            face(0, "Chara1"),
            c(LOOP, 0, &[], ""),
            say(1),
            c(COND_BRANCH, 1, &[], ""),
            bare(2),
            c(COND_ELSE, 1, &[], ""),
            face(2, ""),
            c(COND_END, 1, &[], ""),
            c(END_LOOP, 0, &[], ""),
        ];
        assert_eq!(of_page(two), [3]);
        // And the frame in one more, from a label.
        let three = vec![
            face(0, "Chara1"),
            frame(0, "1:box"),
            c(LABEL, 0, &[1], ""),
            say(0),
            c(SHOW_CHOICE, 0, &[0], ""),
            c(SHOW_CHOICE_OPTION, 0, &[0], ""),
            bare(1),
            c(SHOW_CHOICE_OPTION, 0, &[1], ""),
            face(1, ""),
            c(SHOW_CHOICE_OPTION, 0, &[2], ""),
            frame(1, ""),
            c(SHOW_CHOICE_END, 0, &[], ""),
            c(JUMP_TO_LABEL, 0, &[1], ""),
        ];
        assert!(of_page(three).contains(&4));
    }

    #[test]
    fn a_frame_and_a_face_are_a_background() {
        let frame = |at: u8| {
            c(
                CHANGE_SYSTEM_GRAPHICS,
                0,
                &[],
                &format!("{FRAME_PREFIX}{at}:box"),
            )
        };
        assert_eq!(of_page(vec![bare(0), frame(1), say(0)]), [0; 0]);
        // One somewhere else is not this box's.
        assert_eq!(of_page(vec![bare(0), frame(2), say(0)]), [3]);
        let gone = c(CHANGE_SYSTEM_GRAPHICS, 0, &[], FRAME_PREFIX);
        assert_eq!(of_page(vec![bare(0), frame(1), gone, say(0)]), [4]);
        let face = |name| c(CHANGE_FACE_GRAPHIC, 0, &[0, 0, 0], name);
        assert_eq!(of_page(vec![bare(0), face("Chara1"), say(0)]), [0; 0]);
        assert_eq!(of_page(vec![bare(0), face(""), say(0)]), [3]);
    }

    #[test]
    fn it_is_on_the_map_the_page_took_the_hero_to() {
        let page = vec![bare(0), c(TELEPORT, 0, &[2, 5, 5], ""), say(0)];
        let maps = [map(1, page), map(2, vec![])];
        assert_eq!(lines(&maps, &[], &[]), [(2, vec![3])]);
        let back = c(RECALL_TO_LOCATION, 0, &[1, 2, 3], "");
        let there = c(TELEPORT, 0, &[2, 5, 5], "");
        let maps = [map(1, vec![bare(0), there, back, say(0)]), map(2, vec![])];
        assert_eq!(lines(&maps, &[], &[]), [(1, vec![4])]);
    }

    #[test]
    fn a_common_event_is_where_it_is_called_or_everywhere() {
        let commons = [(7, vec![say(0)]), (8, vec![bare(0), say(0)])];
        let with = c(MESSAGE_OPTIONS, 0, &[0, 2, 0, 0], "");
        let calls = vec![bare(0), c(CALL_EVENT, 0, &[0, 7], ""), with];
        let maps = [map(1, calls), map(2, vec![])];
        assert_eq!(lines(&maps, &commons, &[]), [(1, vec![1])]);
        assert_eq!(
            lines(&maps, &commons, &[8]),
            [(1, vec![2, 1]), (2, vec![2])]
        );
    }

    #[test]
    fn what_a_page_leaves_is_what_the_next_finds() {
        let to = |map| c(TELEPORT, 0, &[map, 5, 5], "");
        let maps = [
            map(1, vec![bare(0), to(2)]),
            // Says it, and goes on to the third as it was.
            map(2, vec![say(0), to(3)]),
            map(3, vec![say(0)]),
            // Nobody comes here without the background.
            map(4, vec![say(0)]),
        ];
        assert_eq!(lines(&maps, &[], &[]), [(2, vec![1]), (3, vec![1])]);
        let all: Vec<&GameMap> = maps.iter().collect();
        let found = find(&all, &[], &BTreeMap::new(), &BTreeSet::new());
        assert!(found[&2][0].inherited);
        // A page that ends early leaves it too.
        let early = vec![
            say(0),
            bare(0),
            c(END_EVENT_PROCESSING, 0, &[], ""),
            c(MESSAGE_OPTIONS, 0, &[0, 2, 0, 0], ""),
        ];
        assert_eq!(lines(&[map(1, early)], &[], &[]), [(1, vec![1])]);
    }
}
