//! Still events that come and go together, drawn into the background as a
//! group: one condition shows them all, and the console writes the cells
//! they are drawn on when it changes.
//!
//! A blood trail along a road, on a switch: seventy-two events of one page
//! each, on the layer below the hero, each a piece drawn past its 16x16
//! cell so that the pieces join. As objects they cost the console a 32x32
//! sprite each —four slivers on every line they cross, past the PPU's 34 on
//! a row of them, which drops the characters at the front of the OAM, the
//! hero among them— and a pass through the placing of sprites every frame.
//! [`crate::posed`] cannot take them: what an event draws past its cell is
//! painted into the cells around it once, and these go away.
//!
//! So the group is drawn as a whole: every cell any of them draws on gets a
//! block of the background with all of them over it —behind and in front
//! of each other as RM2k stacks them—, and the map's own block stays for
//! when they are not there. The members leave the table of drawn events:
//! their pages still run, from the page tables, and one of them, the
//! leader, is the one the console asks whether its page is active —its
//! pages are the others' too—: `posed.s` in the runtime writes the group's
//! cells into the grid when the map is entered, when it comes back from a
//! battle, and when a refresh changes the leader's page, and the window
//! is built again from the grid the way a `TileSubstitution` builds it.
//!
//! **Who can be a member**: an event of one page that asks for something
//! —the condition the group shares, every field of it—, draws a graphic
//! and nothing a page or a route can change: what keeps one still event
//! from being drawn into its cell keeps it out of a group too —see
//! [`crate::posed`]—, and so does a route that turns it, a translucent page
//! or a page that can erase it: an `EraseEvent` of its own or one a call
//! reaches —[`may_erase`]—. Its commands
//! may run: a touch page of the trail's stays a touch page. The ones the
//! console's RAM leaves out are painted with their group, which is all they
//! were. A group needs one member drawn past its cell —one that fits it is
//! [`crate::posed`]'s, at a block per pose—, one in the table, its
//! leader, and two members at least: a single one is cheaper as an
//! object than a window built again each time it comes or goes.
//!
//! **What would be drawn wrong, and so is refused**: a character that can
//! stand behind a member, which RM2k draws under it and the background
//! cannot —the same rule as [`crate::posed::spill`]'s, counting only the
//! pages that draw something, since a page with no graphic draws nothing
//! under anyone—; a cell a substitution swaps, which has blocks of its own;
//! a cell past the map's edge.

use crate::events::{Event, LAYER_BELOW, LAYER_SAME};
use crate::fail::Result;
use crate::pieces::{reached, Commons};
use crate::posed::{Cell, Wants};
use crate::sheets::Drawer;
use crate::sprites::npc::Npc;
use rm2k_render::Picture;
use rm2k_rules::charset::{character_origin, OFFSET_X, OFFSET_Y, POSE_HEIGHT, POSE_WIDTH};
use rm2k_rules::chipset::TILE;
use rm2k_rules::reach::Stander;
use std::collections::{BTreeMap, BTreeSet};

/// `EraseEvent`: a member whose page erases it can go away without the
/// others.
const ERASE_EVENT: i32 = 12320;

/// The fewest members a group takes: see [`select`].
pub const MIN_MEMBERS: usize = 2;

/// One of a group.
#[derive(Clone, Debug)]
pub struct Member {
    /// Its index in the map's table, or `None` for one the RAM left out.
    pub event: Option<usize>,
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub layer: i32,
    /// What it draws, the 24x32 of its pose standing on its cell.
    pub frame: Picture,
}

/// A group: its members, and the one whose page the console asks.
#[derive(Clone, Debug)]
pub struct Group {
    /// The index in the map's table of the member the console asks.
    pub leader: usize,
    pub members: Vec<Member>,
}

impl Group {
    pub fn ids(&self) -> Vec<i32> {
        self.members.iter().map(|m| m.id).collect()
    }

    /// The members in the table, by index: no rows of their own.
    pub fn in_table(&self) -> impl Iterator<Item = usize> + '_ {
        self.members.iter().filter_map(|m| m.event)
    }

    /// The members the RAM left out, by RM2k id: painted with the group.
    pub fn left_out(&self) -> impl Iterator<Item = i32> + '_ {
        self.members
            .iter()
            .filter(|m| m.event.is_none())
            .map(|m| m.id)
    }

    /// The cells of the map any of them draws on, in order.
    pub fn cells(&self, width: usize) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .members
            .iter()
            .flat_map(|m| drawn_on(m, width))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// One cell of the extension per cell they draw on, with all of them
    /// that draw on it over it, back to front: see [`crate::posed::compose`].
    pub fn extension(&self, width: usize) -> Vec<Cell> {
        let mut order: Vec<&Member> = self.members.iter().collect();
        order.sort_by_key(|m| (m.layer, m.y, m.x, m.id));
        self.cells(width)
            .into_iter()
            .map(|at| {
                let (cx, cy) = ((at % width) as i32, (at / width) as i32);
                let stack = order
                    .iter()
                    .filter(|m| drawn_on(m, width).contains(&at))
                    .map(|m| ((m.x - cx, m.y - cy), m.frame.clone()))
                    .collect();
                (at, stack)
            })
            .collect()
    }
}

/// The cells of the map `m` draws an opaque pixel on.
fn drawn_on(m: &Member, width: usize) -> Vec<usize> {
    let mut out: Vec<usize> = pixels(m)
        .into_iter()
        .filter(|&(x, y)| x >= 0 && y >= 0)
        .map(|(x, y)| (y / TILE as i64) as usize * width + (x / TILE as i64) as usize)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// `m`'s opaque pixels, on the map.
fn pixels(m: &Member) -> Vec<(i64, i64)> {
    let tile = TILE as i64;
    let (x0, y0) = (
        i64::from(m.x) * tile + OFFSET_X as i64,
        i64::from(m.y) * tile + OFFSET_Y as i64,
    );
    m.frame
        .rgba
        .chunks(4)
        .enumerate()
        .filter(|(_, px)| px[3] != 0)
        .map(|(k, _)| {
            (
                x0 + (k % m.frame.width) as i64,
                y0 + (k / m.frame.width) as i64,
            )
        })
        .collect()
}

/// Whether every pixel `m` draws is inside its own cell.
fn fits(m: &Member) -> bool {
    crate::posed::inside_the_cell(&m.frame)
}

/// A candidate: its page's condition, as the dump has it, and itself.
type Candidate = (String, Member);

/// Whether running event `e`'s page can erase it: an `EraseEvent` of its
/// own, or one in what a call among its commands reaches —a common event,
/// another page, and theirs, [`reached`]—, or a call by a variable, which
/// reaches what nobody can say. The same rule `posed`'s `always_there` asks
/// of an event drawn alone since 2026-12-04; until 2026-12-15 any call kept
/// an event out of a group, as if every call could erase it.
fn may_erase(events: &[Event], e: usize, commons: &Commons) -> bool {
    reached(events, e, commons)
        .is_none_or(|commands| commands.iter().any(|(code, _)| *code == ERASE_EVENT))
}

/// What `event` draws as a member, or why it is not one. `condition` is
/// its page's condition, every field of it, as text; `None` for a page
/// that asks for nothing. `erases`, whether its page can erase it:
/// [`may_erase`].
fn candidate(
    drawer: &mut Drawer,
    event: &Event,
    npc: &Npc,
    condition: Option<String>,
    erases: bool,
) -> Result<std::result::Result<(String, Picture, i32), &'static str>> {
    let [page] = event.pages.as_slice() else {
        return Ok(Err("it has more than one page"));
    };
    let Some(condition) = condition else {
        return Ok(Err("its page asks for nothing"));
    };
    if !crate::events::supported(event) {
        return Ok(Err("the console does not check its page's condition"));
    }
    if page.translucent {
        return Ok(Err("it is translucent"));
    }
    if !matches!(page.layer, LAYER_BELOW | LAYER_SAME) {
        return Ok(Err("a page puts it above the hero"));
    }
    if erases {
        return Ok(Err("its page can erase it"));
    }
    let Some(Some((name, index, pose))) = npc.graphics.first() else {
        return Ok(Err("its page draws nothing"));
    };
    let Some(sheet) = drawer.draw(name)? else {
        return Ok(Err("its CharSet is missing"));
    };
    let (ox, oy) = character_origin(*index);
    let frame = sheet.crop(
        (ox + pose % 3 * POSE_WIDTH) as i64,
        (oy + pose / 3 * POSE_HEIGHT) as i64,
        POSE_WIDTH as usize,
        POSE_HEIGHT as usize,
    );
    Ok(Ok((condition, frame, page.layer)))
}

/// The groups of the map, and why each group that would be drawn wrong is
/// refused, as `(why, its members' RM2k ids)`.
///
/// `rows` are the drawn events of the table and `conditions` each event's
/// page condition as text, by RM2k id; `left` the drawn events the RAM
/// left out, with `all`, the whole map's events, which their indices are
/// of. `forbidden` are cells something else of the map draws into the
/// background on its own —a baked event, a decoration—, which a group
/// cannot hold blocks of.
#[allow(clippy::too_many_arguments)]
pub fn select(
    drawer: &mut Drawer,
    events: &[Event],
    rows: &[Npc],
    all: &[Event],
    left: &[Npc],
    conditions: &BTreeMap<i32, String>,
    wants: &Wants,
    forbidden: &BTreeSet<usize>,
) -> Result<(Vec<Group>, BTreeMap<&'static str, Vec<i32>>)> {
    let mut not: BTreeMap<&'static str, Vec<i32>> = BTreeMap::new();
    let Some(named) = crate::posed::named(events, wants.common) else {
        return Ok((Vec::new(), not));
    };
    let mut candidates: Vec<Candidate> = Vec::new();
    for npc in rows {
        let e = npc.event;
        if wants.taken.contains(&e) {
            continue;
        }
        let event = &events[e];
        // Only the ones that come and go: an event whose page asks for
        // nothing is no group's, and is not counted as refused.
        let Some(condition) = conditions.get(&event.id) else {
            continue;
        };
        if event.pages.len() != 1 {
            continue;
        }
        // What keeps one from being drawn into its cell —see `posed`—, and
        // a route that turns it, keep it out of any group: not a member,
        // and nothing to say of it, as of any event that is no group's.
        if crate::posed::why_not(drawer, event, npc, wants, &named)?.is_err() {
            continue;
        }
        let routed = wants
            .pages
            .iter()
            .any(|p| p.compiles && p.route_targets.contains(&e));
        if routed {
            continue;
        }
        let erases = may_erase(events, e, wants.commons);
        match candidate(drawer, event, npc, Some(condition.clone()), erases)? {
            Err(_) => {}
            Ok((condition, frame, layer)) => candidates.push((
                condition,
                Member {
                    event: Some(e),
                    id: event.id,
                    x: event.x,
                    y: event.y,
                    layer,
                    frame,
                },
            )),
        }
    }
    // The ones the RAM left out: nothing names them, and they have no
    // pages to scan, so their own page is all there is to read.
    for npc in left {
        let event = &all[npc.event];
        let Some(condition) = conditions.get(&event.id) else {
            continue;
        };
        let [page] = event.pages.as_slice() else {
            continue;
        };
        if page.move_type != 0
            || page.own_route
            || matches!(page.animation, 1 | 3 | 5)
            || !page.commands.is_empty()
        {
            continue;
        }
        if let Ok((condition, frame, layer)) =
            // Its page has no commands —the `continue` above—: nothing
            // erases it.
            candidate(drawer, event, npc, Some(condition.clone()), false)?
        {
            candidates.push((
                condition,
                Member {
                    event: None,
                    id: event.id,
                    x: event.x,
                    y: event.y,
                    layer,
                    frame,
                },
            ));
        }
    }
    let mut by_condition: BTreeMap<String, Vec<Member>> = BTreeMap::new();
    for (condition, member) in candidates {
        by_condition.entry(condition).or_default().push(member);
    }
    let mut out = Vec::new();
    for (_, members) in by_condition {
        // One drawn past its cell, or `posed` draws them all, a block per
        // pose; and one in the table, whose page the console asks.
        if members.iter().all(fits) {
            continue;
        }
        // And two at least: each time the condition changes the console
        // builds the window again, some 280 lines once, where one object
        // costs it a line or two a frame —the trail's 72 cost `build_oam`
        // 87—. A Blurred Line's map 118 has one such event, and it stays
        // an object.
        if members.len() < MIN_MEMBERS {
            continue;
        }
        let Some(leader) = members.iter().filter_map(|m| m.event).min() else {
            continue;
        };
        let group = Group { leader, members };
        match refused(&group, events, wants, forbidden) {
            Some(why) => not.entry(why).or_default().extend(group.ids()),
            None => out.push(group),
        }
    }
    Ok((out, not))
}

/// Why `group` would be drawn wrong, or `None`.
fn refused(
    group: &Group,
    events: &[Event],
    wants: &Wants,
    forbidden: &BTreeSet<usize>,
) -> Option<&'static str> {
    let (w, h) = (wants.width as i64, wants.height as i64);
    let tile = TILE as i64;
    for m in &group.members {
        for (x, y) in pixels(m) {
            if x < 0 || y < 0 || x >= w * tile || y >= h * tile {
                return Some("it is drawn past the map's edge");
            }
        }
    }
    let cells = group.cells(wants.width);
    for &at in &cells {
        if wants.apart.contains(&wants.lower[at]) || wants.apart.contains(&wants.upper[at]) {
            return Some("it is drawn onto a cell a substitution swaps");
        }
        if forbidden.contains(&at) {
            return Some("it is drawn onto a cell something else is drawn into");
        }
    }
    let standing = wants.standing?;
    let ids: BTreeSet<i32> = group.members.iter().map(|m| m.id).collect();
    let by_id = |id: i32| events.iter().position(|e| e.id == id);
    for s in standing {
        let (layers, who): (Vec<i32>, Option<i32>) = match s.who {
            Stander::Hero => (vec![LAYER_SAME], None),
            Stander::AnyEvent => (vec![LAYER_BELOW, LAYER_SAME], None),
            Stander::Event(id) => {
                if ids.contains(&id) {
                    continue;
                }
                let Some(e) = by_id(id) else {
                    continue;
                };
                let event = &events[e];
                let at = event.y as usize * wants.width + event.x as usize;
                let still = s.cells.len() == 1 && s.cells.contains(&at) && s.risen.is_empty();
                if still && wants.taken.contains(&e) {
                    continue;
                }
                // Only the pages that draw: one with no graphic draws
                // nothing under the group. Unless a route dresses it.
                let dressed = wants.dressed.contains(&e);
                let layers = event
                    .pages
                    .iter()
                    .filter(|p| dressed || !(p.name.is_empty() && p.index == 0))
                    .map(|p| p.layer)
                    .collect();
                (layers, Some(id))
            }
        };
        if layers.is_empty() {
            continue;
        }
        for m in &group.members {
            let px = pixels(m);
            let me = (m.x, m.y, m.layer, m.id);
            for (cells, risen) in [(&s.cells, false), (&s.risen, true)] {
                for &at in cells.iter() {
                    if crate::posed::covers(at, risen, &px, wants.width, me, &layers, who) {
                        return Some("someone can stand behind what it draws");
                    }
                }
            }
        }
    }
    None
}

/// What the console reads of one: the leader, and each cell's place with
/// the block it shows with the group and the one without.
///
/// Its fields are its keys in the map's answer, in this order: see
/// [`crate::answer`].
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Placed {
    pub leader: usize,
    /// `(x, y, with, without)` per cell.
    pub cells: Vec<(i32, i32, u16, u16)>,
}

/// Each one's cells, from the blocks the extension's cells got —`blocks`,
/// in the order of [`Group::extension`], one group after the other— and
/// the block of each cell as the map draws it.
pub fn placed(
    groups: &[Group],
    width: usize,
    blocks: &[u16],
    own: impl Fn(usize) -> u16,
) -> Vec<Placed> {
    let mut k = 0;
    groups
        .iter()
        .map(|g| {
            let cells = g
                .cells(width)
                .into_iter()
                .map(|at| {
                    let with = blocks[k];
                    k += 1;
                    ((at % width) as i32, (at / width) as i32, with, own(at))
                })
                .collect();
            Placed {
                leader: g.leader,
                cells,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A member whose page calls the message box's common event can still
    /// be one; one whose call reaches an `EraseEvent`, or calls by a
    /// variable, which may reach anything, cannot, nor one that erases
    /// itself. Until 2026-12-15 any call kept it out.
    #[test]
    fn a_call_keeps_a_member_out_only_if_what_it_reaches_erases() {
        const CALL: i32 = 12330;
        let commons: Commons = BTreeMap::from([
            (2, vec![(10110, vec![0])]),
            (4, vec![(ERASE_EVENT, vec![])]),
        ]);
        let with = |commands: Vec<(i32, Vec<i32>)>| {
            [Event {
                id: 1,
                x: 0,
                y: 0,
                pages: vec![crate::events::Page {
                    name: "Town".into(),
                    index: 0,
                    pose: 1,
                    layer: LAYER_BELOW,
                    speed: 3,
                    animation: 0,
                    move_type: 0,
                    own_route: false,
                    hidden: None,
                    translucent: false,
                    conditions: Vec::new(),
                    commands,
                }],
            }]
        };
        assert!(!may_erase(&with(vec![(CALL, vec![0, 2, 0])]), 0, &commons));
        assert!(may_erase(&with(vec![(CALL, vec![0, 4, 0])]), 0, &commons));
        assert!(may_erase(&with(vec![(CALL, vec![2, 7, 0])]), 0, &commons));
        assert!(may_erase(&with(vec![(ERASE_EVENT, vec![])]), 0, &commons));
        assert!(!may_erase(&with(vec![]), 0, &commons));
    }

    /// A 24x32 frame with `opaque` pixels.
    fn frame(opaque: &[(usize, usize)]) -> Picture {
        let (w, h) = (POSE_WIDTH as usize, POSE_HEIGHT as usize);
        let mut rgba = vec![0u8; w * h * 4];
        for &(x, y) in opaque {
            rgba[(y * w + x) * 4 + 3] = 255;
        }
        Picture {
            width: w,
            height: h,
            rgba,
        }
    }

    fn member(id: i32, x: i32, y: i32, frame: Picture) -> Member {
        Member {
            event: Some(id as usize),
            id,
            x,
            y,
            layer: LAYER_BELOW,
            frame,
        }
    }

    /// A piece of trail whose top half is on the cell above: the group
    /// draws on its own cell and that one.
    #[test]
    fn a_member_draws_on_the_cells_its_pixels_fall_on() {
        let tall = frame(&[(10, 2), (10, 30)]);
        let m = member(1, 3, 2, tall);
        let width = 8;
        assert_eq!(drawn_on(&m, width), vec![8 + 3, 2 * 8 + 3]);
        assert!(!fits(&m));
        assert!(fits(&member(2, 3, 2, frame(&[(4, 16), (19, 31)]))));
    }

    /// Two pieces one above the other, each drawing on the cell above it:
    /// the middle cell carries both, the upper one behind, as RM2k stacks
    /// them by row; the top cell only the upper one's head.
    #[test]
    fn a_cell_two_members_draw_on_stacks_them_in_rm2k_order() {
        let tall = frame(&[(10, 2), (10, 30)]);
        let group = Group {
            leader: 1,
            members: vec![member(2, 1, 2, tall.clone()), member(1, 1, 1, tall)],
        };
        let width = 4;
        assert_eq!(group.cells(width), vec![1, 5, 9]);
        let cells = group.extension(width);
        assert_eq!(cells.len(), 3);
        let offsets = |k: usize| cells[k].1.iter().map(|(d, _)| *d).collect::<Vec<_>>();
        assert_eq!(cells[0].0, 1);
        assert_eq!(offsets(0), [(0, 1)]);
        assert_eq!(cells[1].0, 5);
        assert_eq!(offsets(1), [(0, 0), (0, 1)]);
        assert_eq!(offsets(2), [(0, 0)]);
    }

    /// Each cell's block with the group, in the extension's order, and the
    /// map's own without it.
    #[test]
    fn each_cell_gets_its_block_with_and_without_the_group() {
        let tall = frame(&[(10, 2), (10, 30)]);
        let groups = vec![
            Group {
                leader: 0,
                members: vec![member(0, 1, 1, tall.clone())],
            },
            Group {
                leader: 3,
                members: vec![member(3, 2, 3, tall)],
            },
        ];
        let placed = placed(&groups, 4, &[40, 41, 42, 43], |at| at as u16);
        assert_eq!(placed[0].leader, 0);
        assert_eq!(placed[0].cells, vec![(1, 0, 40, 1), (1, 1, 41, 5)]);
        assert_eq!(placed[1].cells, vec![(2, 2, 42, 10), (2, 3, 43, 14)]);
    }

    /// The members' pixels, on the map: a piece on (0, 1) whose frame's
    /// pixel (4, 16) is the cell's top-left corner.
    #[test]
    fn a_member_s_pixels_stand_on_its_cell() {
        let m = member(0, 0, 1, frame(&[(4, 16), (3, 0)]));
        let mut px = pixels(&m);
        px.sort_unstable();
        assert_eq!(px, vec![(-1, 0), (0, 16)]);
    }
}
