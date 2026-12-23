//! A map's events as the port sees them, and the ones that are drawn.
//!
//! The events come from the dump in id order, with their pages in id order;
//! with the names the port gives some graphics —a translucent one baked
//! against its cell, one drawn apart from the hero—, which arrive in the
//! request; and, in the map where a test starts, an empty event first.

use crate::sprites::character::Key;
use crate::sprites::npc::{Graphic, Npc};
use crate::sprites::split::TILE_PREFIX;
use ditto::schema::{Event as DumpEvent, EventPage};
use rm2k_rules::event::looks_of;
use rm2k_rules::passability::{ABOVE, ALL};
use std::collections::BTreeMap;

/// The suffix a translucent CharSet baked against its cell carries, with
/// the map and the cell after it.
pub const BAKED_SUFFIX: &str = "~horneado";

pub use crate::sprites::split::{mixed, MIXED_SUFFIX};

/// The first tile id of the upper layer.
pub const UPPER_BASE: i32 = 10000;

/// An event's three layers: only the hero's collides with him.
pub const LAYER_BELOW: i32 = 0;
pub const LAYER_SAME: i32 = 1;

/// The conditions the console checks. The timer travels in the variable's
/// place in the page record, so a page that asks for both leaves its event
/// out of the page table —see `map_pages` in rm2k-snes-events— and its
/// graphic does not follow its pages.
const SUPPORTED: [&str; 6] = ["switch_a", "switch_b", "actor", "variable", "item", "timer"];

/// An event page, with what the port reads of it.
#[derive(Clone, Debug)]
pub struct Page {
    pub name: String,
    pub index: i32,
    pub pose: i32,
    pub layer: i32,
    pub speed: i32,
    pub animation: i32,
    pub move_type: i32,
    pub own_route: bool,
    /// The CharSet it is drawn with in the editor, if a later page hides it
    /// for good and the rest here is that one's: see `Ask::hidden`.
    pub hidden: Option<Key>,
    /// Whether it is translucent: the event's transparency starts at 3.
    pub translucent: bool,
    /// The conditions it asks for, by name.
    pub conditions: Vec<&'static str>,
    /// The commands, as `(code, parameters)`.
    pub commands: Vec<(i32, Vec<i32>)>,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub pages: Vec<Page>,
}

fn conditions(page: &EventPage) -> Vec<&'static str> {
    let f = &page.condition.flags;
    [
        ("switch_a", f.switch_a),
        ("switch_b", f.switch_b),
        ("variable", f.variable),
        ("item", f.item),
        ("actor", f.actor),
        ("timer", f.timer),
    ]
    .into_iter()
    .filter(|(_, on)| *on)
    .map(|(n, _)| n)
    .collect()
}

/// The map's events: sorted by id, their pages too, each graphic with the
/// name the port gives it —`names`, by `(event id, page id)`—, and an empty
/// one first if a test starts here. A page that can never show looks like the
/// one that hides it: see [`looks_of`].
pub fn events(
    dump: &[DumpEvent],
    names: &BTreeMap<(i32, i32), String>,
    test_event: bool,
) -> Vec<Event> {
    let mut sorted: Vec<&DumpEvent> = dump.iter().collect();
    sorted.sort_by_key(|e| e.id);
    let mut out = Vec::with_capacity(sorted.len() + 1);
    if test_event {
        // It goes first because the console walks the events from the lowest
        // to the highest, and the test's page has to run before the game's.
        // It has no pages: it only takes index 0.
        out.push(Event {
            id: 0,
            x: 0,
            y: 0,
            pages: Vec::new(),
        });
    }
    for e in sorted {
        let mut pages: Vec<&EventPage> = e.pages.iter().collect();
        pages.sort_by_key(|p| p.id);
        out.push(Event {
            id: e.id,
            x: e.x,
            y: e.y,
            pages: pages
                .into_iter()
                .map(|p| (p, looks_of(e, p)))
                .map(|(p, looks)| Page {
                    name: names
                        .get(&(e.id, looks.id))
                        .cloned()
                        .unwrap_or_else(|| looks.character_name.clone()),
                    index: looks.character_index,
                    pose: rm2k_rules::charset::page_pose(looks),
                    layer: looks.layer.to_i32(),
                    speed: p.move_speed.to_i32(),
                    animation: looks.animation_type.to_i32(),
                    move_type: p.move_type.to_i32(),
                    own_route: !p.move_route.move_commands.is_empty(),
                    hidden: (looks.id != p.id && !p.character_name.is_empty())
                        .then(|| (p.character_name.clone(), p.character_index)),
                    translucent: looks.translucent,
                    conditions: conditions(p),
                    commands: p
                        .event_commands
                        .iter()
                        .map(|c| (c.code.to_i32(), c.parameters.clone()))
                        .collect(),
                })
                .collect(),
        });
    }
    out
}

/// The name of the made-up sheet of an event drawn with upper-layer tile
/// `index` of this ChipSet.
pub fn tile_name(chipset: &str, index: i32) -> String {
    format!("{TILE_PREFIX}{chipset}:{index}")
}

/// A baked CharSet's name without where it stands, or a mixed one's
/// without its suffix: what it draws.
pub fn unbaked(name: &str) -> &str {
    match name
        .find(&format!("{BAKED_SUFFIX}:"))
        .or_else(|| name.find(MIXED_SUFFIX))
    {
        Some(at) => &name[..at],
        None => name,
    }
}

/// Whether a graphic's name is a translucent page's that the port does not
/// draw opaque: baked against its cell, or mixed by the console.
pub fn translucent_name(name: &str) -> bool {
    name.contains(&format!("{BAKED_SUFFIX}:")) || name.contains(MIXED_SUFFIX)
}

/// Whether a graphic is a translucent CharSet blended against the cell it
/// stands on —see `decorate_translucent` in rm2k-snes-convert—: its colours
/// are its own over the map's under it, so each cell is a graphic of its
/// own, and a row of window lights over different carpets asks for a
/// palette each. Which of them yield their palettes first is the map's: see
/// `Ask::yielding` in the split.
pub fn blended(key: &Key) -> bool {
    key.0.contains(&format!("{BAKED_SUFFIX}:"))
}

/// What a page draws: its CharSet, or the sheet of its tile; `None` without
/// a CharSet and with tile 0.
pub fn page_graphic(page: &Page, chipset: &str) -> Option<Graphic> {
    if page.name.is_empty() && page.index == 0 {
        return None;
    }
    Some(if page.name.is_empty() {
        (tile_name(chipset, page.index), 0, page.pose)
    } else {
        (page.name.clone(), page.index, page.pose)
    })
}

/// The passage bits an event drawn with `charset` on `layer` imposes on
/// its cell: a tile on the lower layer imposes its own, unless it goes
/// above the hero.
pub fn tile_passability(flags: &[u8], charset: &str, layer: i32) -> Option<u8> {
    let base = unbaked(charset);
    if layer != LAYER_BELOW || !base.starts_with(TILE_PREFIX) {
        return None;
    }
    let index: i32 = base.rsplit(':').next()?.parse().ok()?;
    let value = flags[(UPPER_BASE + index) as usize];
    (value & ABOVE == 0).then_some(value & ALL)
}

/// Whether the console understands the conditions of all the event's pages,
/// which is what lets its graphic follow them.
pub(crate) fn supported(event: &Event) -> bool {
    event.pages.iter().all(|p| {
        p.conditions.iter().all(|c| SUPPORTED.contains(c))
            && !(p.conditions.contains(&"timer") && p.conditions.contains(&"variable"))
    })
}

/// The page RM2k shows in a freshly started game: the last one without a
/// condition.
fn active_page(event: &Event) -> Option<&Page> {
    event.pages.iter().rev().find(|p| p.conditions.is_empty())
}

/// RM2k's `animation_type` 1 and 3, "Continuous" and "Fixed
/// Dir/Continuous": a page whose character steps while it stands.
fn continuous(page: &Page) -> bool {
    matches!(page.animation, 1 | 3)
}

/// RM2k's `animation_type` 2 to 4, the two "Fixed Dir" and "Fixed Graphic": a
/// page that always faces its own way.
fn fixes_direction(page: &Page) -> bool {
    matches!(page.animation, 2..=4)
}

/// The events that are drawn, with their pose and whether they block.
///
/// Every event with a graphic on **some** page gets in, even if the page
/// active at load has none: a door is a page without a graphic and another
/// with the rubble tile. `visible` says whether it is seen at load, and
/// `changes` whether the row follows the active page —its graphic, and the
/// layer and transparency it draws it with; only for events whose
/// conditions the console understands—. If the first page has a condition,
/// there may be none active: drawing nothing is one more state.
pub fn collect_npcs(events: &[Event], chipset: &str, flags: &[u8]) -> Vec<Npc> {
    let mut npcs = Vec::new();
    for (number, event) in events.iter().enumerate() {
        let graphics: Vec<Option<Graphic>> = event
            .pages
            .iter()
            .map(|p| page_graphic(p, chipset))
            .collect();
        if graphics.iter().all(Option::is_none) {
            continue;
        }
        // What each page looks like: its graphic and, if it draws one, the
        // layer and the transparency it draws it with, which the row takes
        // from the page too —`page_graphic` in the runtime's
        // event_pages.s—. A door whose open page keeps the tile and only
        // lifts it above the hero (Zounds' map 19) changes as much as one
        // whose tile changes: with the graphic alone it did not follow the
        // page, its row kept the hero's layer, and the hero was drawn over
        // the open door once he stood on its cell.
        let looks: Vec<Option<(Graphic, i32, bool)>> = event
            .pages
            .iter()
            .zip(&graphics)
            .map(|(p, g)| g.clone().map(|g| (g, p.layer, p.translucent)))
            .collect();
        let mut possible: Vec<&Option<(Graphic, i32, bool)>> = Vec::new();
        for g in &looks {
            if !possible.contains(&g) {
                possible.push(g);
            }
        }
        let none = None;
        if event
            .pages
            .first()
            .is_some_and(|p| !p.conditions.is_empty())
            && !possible.contains(&&none)
        {
            possible.push(&none);
        }
        let supported = supported(event);
        let changes = possible.len() > 1 && supported;
        let active = active_page(event);
        let visible = active.is_some_and(|p| page_graphic(p, chipset).is_some());
        if !visible && !changes {
            continue;
        }
        let page = if visible {
            active.unwrap()
        } else {
            event
                .pages
                .iter()
                .zip(&graphics)
                .find(|(_, g)| g.is_some())
                .map(|(p, _)| p)
                .unwrap()
        };
        let (charset, index, pose) = page_graphic(page, chipset).unwrap();
        let tile_pass = if visible {
            tile_passability(flags, &charset, page.layer)
        } else {
            None
        };
        npcs.push(Npc {
            event: number,
            x: event.x,
            y: event.y,
            charset,
            index,
            pose,
            layer: page.layer,
            blocks: page.layer == LAYER_SAME,
            speed: page.speed,
            animates: continuous(page),
            visible,
            translucent: visible && page.translucent,
            changes,
            steps: event
                .pages
                .iter()
                .zip(&graphics)
                .map(|(p, g)| g.is_some() && continuous(p))
                .collect(),
            graphics,
            layers: event.pages.iter().map(|p| p.layer).collect(),
            tile_pass,
            outside: Default::default(),
            appears: false,
        });
    }
    npcs
}

/// What the pages that walk by themselves change of who steps in place:
/// `walks` says which do, by event index and page. Such a page steps with
/// the counter of its route's slot, not in place; which ones are is the
/// event compiler's to say —a custom route with no commands, or one it
/// leaves out, stands—.
///
/// And a page that starts or stops the feet changes what the row shows, as
/// one with another graphic does: the row follows it. The people of The
/// Frozen World's map 9 kept stepping after the page that stops time for
/// them, until 2026-12-19.
pub fn follow_steps(npcs: &mut [Npc], events: &[Event], walks: impl Fn(usize, usize) -> bool) {
    for npc in npcs {
        let event = &events[npc.event];
        for (page, steps) in npc.steps.iter_mut().enumerate() {
            *steps &= !walks(npc.event, page);
        }
        // The page its row starts with, as `collect_npcs` chose it.
        let active = event.pages.iter().rposition(|p| p.conditions.is_empty());
        let draws = |page: &usize| npc.graphics[*page].is_some();
        let start = active
            .filter(draws)
            .or_else(|| (0..npc.graphics.len()).find(draws))
            .or(active)
            .unwrap_or(0);
        npc.animates &= !walks(npc.event, start);
        npc.changes |= npc.steps_change() && supported(event);
    }
}

/// Who is `turned` —by a route, by the hero it talks to or by spinning— and
/// has pages that fix the direction and others that do not follows its pages
/// too, though they all draw the same: RM2k's `SetupFromPage` turns whoever
/// gets a page that fixes it to the direction of that page, and the console
/// takes that from what the page draws, `page_pose_into_slot`. Until
/// 2026-12-19 it stayed as it was. Who nothing turns already faces there, and
/// its row is left alone: following costs it its place in the background or
/// a slot it shares.
pub fn follow_facing(npcs: &mut [Npc], events: &[Event], turned: impl Fn(usize) -> bool) {
    for npc in npcs {
        let event = &events[npc.event];
        let mut fixes = event
            .pages
            .iter()
            .zip(&npc.graphics)
            .filter(|(_, g)| g.is_some())
            .map(|(p, _)| fixes_direction(p));
        let first = fixes.next();
        let differ = fixes.any(|f| Some(f) != first);
        npc.changes |= differ && turned(npc.event) && supported(event);
    }
}

/// The rows of the events whose pages draw nothing and that a route dresses
/// —command 34—: `dressing` says, by event index, the graphics its routes
/// give it that draw something, in the map's order.
///
/// [`collect_npcs`] leaves out an event without a graphic on any page, and
/// without a row the ROM's `change_graphic` drops the change: in The Book of
/// Three a cutscene places such an event with `ChangeEventLocation`, dresses
/// it with a route and has it talk, and the scene went on with nobody. The
/// row starts hidden, with the first graphic a route gives it, and its
/// graphic follows the page: a page that becomes active draws nothing and
/// hides it again, which is `SetupFromPage` taking the page's empty
/// graphic. The rest —its layer, its speed, its pose— is the page active at
/// load's, or the first one's.
pub fn dressed_by_routes(
    events: &[Event],
    chipset: &str,
    drawn: &std::collections::BTreeSet<usize>,
    dressing: &BTreeMap<usize, Vec<(String, i32)>>,
) -> Vec<Npc> {
    let mut out = Vec::new();
    for (&number, graphics) in dressing {
        let Some(event) = events.get(number) else {
            continue;
        };
        let Some((charset, index)) = graphics.first().cloned() else {
            continue;
        };
        if drawn.contains(&number)
            || event.pages.is_empty()
            || event
                .pages
                .iter()
                .any(|p| page_graphic(p, chipset).is_some())
        {
            continue;
        }
        let supported = supported(event);
        let page = active_page(event).unwrap_or(&event.pages[0]);
        out.push(Npc {
            event: number,
            x: event.x,
            y: event.y,
            charset,
            index,
            pose: page.pose,
            layer: page.layer,
            blocks: page.layer == LAYER_SAME,
            speed: page.speed,
            animates: continuous(page),
            visible: false,
            translucent: false,
            changes: supported,
            graphics: vec![None; event.pages.len()],
            layers: event.pages.iter().map(|p| p.layer).collect(),
            steps: vec![false; event.pages.len()],
            tile_pass: None,
            outside: Default::default(),
            appears: false,
        });
    }
    out
}

/// Where a route command sends: 0 the hero, an event's index plus one, and
/// `None` for "this event" without an owner and an id the map lacks.
pub fn route_target(events: &[Event], who: i32) -> Option<usize> {
    const HERO: i32 = 10001;
    const THIS_EVENT: i32 = 10005;
    if who == HERO {
        return Some(0);
    }
    if who == THIS_EVENT {
        return None;
    }
    events.iter().position(|e| e.id == who).map(|n| n + 1)
}

/// Whether some page of the event draws something different from another:
/// what separates a decoration that is lost from a mechanism —a door that
/// opens— that breaks.
pub fn changes_graphic(event: &Event) -> bool {
    let mut graphics: Vec<(&str, i32)> = event
        .pages
        .iter()
        .map(|p| (p.name.trim(), p.index))
        .collect();
    graphics.sort();
    graphics.dedup();
    graphics.len() > 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn page(name: &str, conditions: Vec<&'static str>) -> Page {
        Page {
            name: name.into(),
            index: 0,
            pose: 7,
            layer: LAYER_SAME,
            speed: 3,
            animation: 0,
            move_type: 0,
            own_route: false,
            hidden: None,
            translucent: false,
            conditions,
            commands: Vec::new(),
        }
    }

    fn event(id: i32, pages: Vec<Page>) -> Event {
        Event {
            id,
            x: 4,
            y: 5,
            pages,
        }
    }

    /// The Frozen World's battle keeps each monster's blow in an event whose
    /// first page wears a plate, under a second with no condition and no
    /// graphic: RM2k never shows it. A plate each, they took the sprite
    /// palettes the cursor's needed.
    #[test]
    fn a_page_under_one_with_no_condition_draws_nothing() {
        let page = |id: i32, name: &str, index: i32, switch_a: bool| {
            let mut page = EventPage {
                id,
                character_name: name.into(),
                character_index: index,
                ..EventPage::default()
            };
            page.condition.flags.switch_a = switch_a;
            page
        };
        let of = |id: i32, pages: Vec<EventPage>| DumpEvent {
            id,
            pages,
            ..DumpEvent::default()
        };
        let dump = [
            of(1, vec![page(1, "Plates", 4, false), page(2, "", 0, false)]),
            of(2, vec![page(1, "", 9, false), page(2, "Guard", 1, false)]),
            of(3, vec![page(1, "Door", 0, false), page(2, "", 0, true)]),
        ];
        let names = BTreeMap::from([((1, 1), "Plates~aparte".to_string())]);
        let events = events(&dump, &names, false);
        let npcs = collect_npcs(&events, "tiles", &[0; 10200]);
        assert_eq!(npcs.iter().map(|n| n.event).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(npcs[0].keys(), [("Guard".to_string(), 1)]);
        assert!(!npcs[0].changes);
        // One that waits for its switch leaves the page under it.
        assert!(npcs[1].visible && npcs[1].changes);
    }

    #[test]
    fn an_event_a_route_dresses_gets_a_hidden_row_that_follows_its_pages() {
        // The Book of Three's map 32: the visitor in the cell has pages
        // without a graphic, and the scene's route dresses it.
        let events = vec![
            event(1, vec![page("Guard", vec![])]),
            event(2, vec![page("", vec![]), page("", vec!["switch_a"])]),
            event(3, vec![page("", vec![])]),
        ];
        let npcs = collect_npcs(&events, "tiles", &[0; 10200]);
        assert_eq!(npcs.iter().map(|n| n.event).collect::<Vec<_>>(), [0]);
        let drawn: BTreeSet<usize> = npcs.iter().map(|n| n.event).collect();
        let dressing = BTreeMap::from([
            (0, vec![("Other".to_string(), 1)]),
            (
                1,
                vec![("Visitor".to_string(), 2), ("Other".to_string(), 1)],
            ),
            (2, vec![]),
        ]);
        let rows = dressed_by_routes(&events, "tiles", &drawn, &dressing);
        // Not the one already drawn, nor the one only dressed blank.
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!((row.event, row.x, row.y), (1, 4, 5));
        assert_eq!((row.charset.as_str(), row.index), ("Visitor", 2));
        assert!(!row.visible && row.changes);
        assert_eq!(row.graphics, vec![None, None]);
    }

    #[test]
    fn who_is_turned_follows_a_page_that_only_fixes_the_direction() {
        let fixed = |animation, conditions| Page {
            animation,
            ..page("Guard", conditions)
        };
        let changes = |animations: [i32; 2], turned: bool| {
            let pages = vec![
                fixed(animations[0], vec![]),
                fixed(animations[1], vec!["switch_a"]),
            ];
            let events = [event(1, pages)];
            let mut npcs = collect_npcs(&events, "tiles", &[0; 10200]);
            follow_facing(&mut npcs, &events, |_| turned);
            npcs[0].changes
        };
        assert!(changes([0, 2], true) && changes([4, 0], true) && changes([5, 2], true));
        assert!(!changes([0, 2], false));
        assert!(!changes([0, 0], true) && !changes([2, 4], true) && !changes([0, 5], true));
    }

    #[test]
    fn a_page_that_only_moves_the_graphic_above_the_hero_is_followed() {
        // Zounds' map 19, "Puerta A-1": the closed door is upper tile 60 on
        // the hero's layer, and the page that opens it, with switch 23, the
        // same tile above the hero. Without following that page the row
        // kept the hero's layer, and the hero, on the door's cell, was drawn
        // over it.
        let tile = |layer, conditions| Page {
            index: 60,
            layer,
            ..page("", conditions)
        };
        let door = event(1, vec![tile(LAYER_SAME, vec![]), tile(2, vec!["switch_a"])]);
        let npcs = collect_npcs(&[door], "tiles", &[0; 10200]);
        assert!(
            npcs[0].changes,
            "the row does not follow the page that lifts the door"
        );
        // And the one that only turns translucent, which the row's
        // transparency follows too.
        let ghost = event(
            1,
            vec![
                page("Ghost", vec![]),
                Page {
                    translucent: true,
                    ..page("Ghost", vec!["switch_a"])
                },
            ],
        );
        assert!(collect_npcs(&[ghost], "tiles", &[0; 10200])[0].changes);
        // A second page that draws the same thing the same way still does
        // not follow: there is nothing to follow.
        let same = event(
            1,
            vec![page("Guard", vec![]), page("Guard", vec!["switch_a"])],
        );
        assert!(!collect_npcs(&[same], "tiles", &[0; 10200])[0].changes);
    }

    #[test]
    fn the_row_follows_the_page_that_starts_or_stops_its_feet() {
        // Whether the row follows the page and whether it starts stepping,
        // with the animation of two pages and which of them walk.
        let row = |first, then, walking: &[usize]| {
            let one = |animation, conditions| Page {
                animation,
                ..page("Keeper", conditions)
            };
            let events = [event(
                1,
                vec![one(first, vec![]), one(then, vec!["switch_a"])],
            )];
            let mut npcs = collect_npcs(&events, "tiles", &[0; 10200]);
            follow_steps(&mut npcs, &events, |_, page| walking.contains(&page));
            (npcs[0].changes, npcs[0].animates)
        };
        assert_eq!(row(1, 0, &[]), (true, true));
        assert_eq!(row(0, 3, &[]), (true, false));
        assert_eq!(row(1, 3, &[]), (false, true));
        // Both walk: their route's slot steps them. And one that walks first
        // and then stands stepping, or the other way round.
        assert_eq!(row(1, 0, &[0, 1]), (false, false));
        assert_eq!(row(1, 1, &[0]), (true, false));
        assert_eq!(row(1, 1, &[1]), (true, true));
    }

    /// A page with pattern 2, mid-step, facing down, of each animation
    /// type: it is baked or drawn on that pattern only with a fixed graphic
    /// (4) or spinning (5); every other character stands on the middle one.
    #[test]
    fn a_character_stands_on_its_middle_pattern() {
        use ditto::schema::{EventPageAnimType, EventPageDirection, EventPageFrame};
        for animation in 0..=6 {
            let dump = DumpEvent {
                id: 1,
                pages: vec![EventPage {
                    id: 1,
                    character_name: "People".into(),
                    character_direction: EventPageDirection::from_i32(2),
                    character_pattern: EventPageFrame::from_i32(2),
                    animation_type: EventPageAnimType::from_i32(animation),
                    ..Default::default()
                }],
                ..Default::default()
            };
            let column = if matches!(animation, 4 | 5) { 2 } else { 1 };
            let read = events(&[dump], &BTreeMap::new(), false);
            assert_eq!(
                read[0].pages[0].pose,
                2 * 3 + column,
                "animation type {animation}"
            );
        }
    }
}
