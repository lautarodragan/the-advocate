//! Which translucent events of a map are drawn with the console's colour
//! math instead of baked against their cell.
//!
//! A translucent page is baked —blended at conversion time with the floor
//! under it, see [`crate::game::decorate_translucent`]—, which is exact
//! while it stands still over a floor that does not change. **An event
//! whose bake goes wrong** is mixed by the console instead: its graphic
//! goes unblended into sprite palettes 4 to 7, the only ones the colour
//! math reaches, and the map turns the math on —`mixed_table` in the
//! runtime—. Wally deals the palettes: see `colour_math` in its
//! `map.rs`. The book's "Translucent events end up opaque" says what the
//! console's math cannot do that RM2k's blend does.
//!
//! An event's bake goes wrong, here, when:
//!
//! * **it walks**: a move type that walks on its own, or a custom one
//!   whose route steps or jumps;
//! * **a page of the map moves it**: a `MoveEvent` whose route steps or
//!   jumps, a `SetEventLocation`, a `SwapEventLocations`, naming it or
//!   "this event" from its own pages;
//! * **what is under it moves**: an animated tile of the lower layer
//!   —water, or one of the three animated tiles— in its cell or the one
//!   above, which its 24x32 pose covers.
//!
//! What is left out, and why, measured on 2026-12-13 over the ten ports
//! (the task `translucent-events-that-move-are-baked-opaque`): an event
//! that walks behind or under it, since the console mixes an object with
//! the map's layers and never with another object, so nothing changes; a
//! `FlashSprite` alone, which flashes the baked colours in place; a route
//! of nothing but RM2k's transparency commands, which do not move it; the
//! common events' `MoveEvent`s, which name an event by number on whatever
//! map calls them; and a panorama, which here only moves under one of
//! these on a map where a page moves it anyway.
//!
//! Every page of such an event that is translucent is mixed: which page is
//! up when the `MoveEvent` runs is not followed.

use ditto::schema;
use std::collections::BTreeSet;

/// liblcf's command codes.
const SET_EVENT_LOCATION: i32 = 10860;
const SWAP_EVENT_LOCATIONS: i32 = 10870;
const MOVE_EVENT: i32 = 11330;
/// A command's "this event", and the first number that is not a map's
/// event (the hero, the vehicles).
const THIS_EVENT: i32 = 10005;
const HERO: i32 = 10001;

/// The move types that walk on their own —random, vertical, horizontal,
/// toward and away from the hero— and the custom one, which walks its
/// route.
const WALKS_ALONE: std::ops::RangeInclusive<i32> = 1..=5;
const MOVE_CUSTOM: i32 = 6;

/// The route commands that change the cell: the eight steps, random,
/// toward and away from the hero, forward, and the jump.
fn steps(code: i32) -> bool {
    (0..=11).contains(&code) || code == 24
}

/// The first lower-layer tile id that does not animate: below it are the
/// three waters (0–2999) and the three animated tiles (3000–3999).
const STILL_LOWER: i16 = 4000;

/// The ids of the events of `map` whose translucent pages are mixed by the
/// console.
pub fn mixed_events(map: &schema::Map) -> BTreeSet<i32> {
    let translucent: Vec<&schema::Event> = map
        .events
        .iter()
        .filter(|e| {
            e.pages
                .iter()
                .any(|p| p.translucent && !p.character_name.is_empty())
        })
        .collect();
    if translucent.is_empty() {
        return BTreeSet::new();
    }
    let mut moved: BTreeSet<i32> = BTreeSet::new();
    for e in &map.events {
        for p in &e.pages {
            let mov = p.move_type.to_i32();
            let route_steps = p
                .move_route
                .move_commands
                .iter()
                .any(|c| steps(c.command_id.to_i32()));
            if WALKS_ALONE.contains(&mov) || (mov == MOVE_CUSTOM && route_steps) {
                moved.insert(e.id);
            }
            for c in &p.event_commands {
                let params = &c.parameters;
                let named: Vec<i32> = match c.code.to_i32() {
                    MOVE_EVENT
                        if rm2k_rules::reach::decode_route(params)
                            .into_iter()
                            .any(steps) =>
                    {
                        params.first().copied().into_iter().collect()
                    }
                    SET_EVENT_LOCATION => params.first().copied().into_iter().collect(),
                    SWAP_EVENT_LOCATIONS => params.iter().take(2).copied().collect(),
                    _ => Vec::new(),
                };
                for who in named {
                    if who == THIS_EVENT {
                        moved.insert(e.id);
                    } else if who > 0 && who < HERO {
                        moved.insert(who);
                    }
                }
            }
        }
    }
    let width = map.width.max(0) as usize;
    let animated_under = |e: &schema::Event| {
        [e.y, e.y - 1].into_iter().any(|y| {
            if e.x < 0 || y < 0 || e.x as usize >= width {
                return false;
            }
            map.lower_layer
                .get(y as usize * width + e.x as usize)
                .is_some_and(|&tile| tile < STILL_LOWER)
        })
    };
    let (mixed, still): (Vec<&schema::Event>, Vec<&schema::Event>) = translucent
        .into_iter()
        .partition(|e| moved.contains(&e.id) || animated_under(e));
    // A still one whose every translucent page draws a graphic a mixed one
    // already draws goes with them: baked, it would be another palette of
    // 0 to 3 —its floor blended in— for the same drawing that is already in
    // 4 to 7, and on a map short of palettes that is a join more. Dooms 2's
    // map 12 shows the same two at (3, 3), still, and at (7, 8), moved.
    let drawn: BTreeSet<(&str, i32)> = mixed.iter().flat_map(|e| graphics(e)).collect();
    let mut ids: BTreeSet<i32> = mixed.iter().map(|e| e.id).collect();
    ids.extend(
        still
            .into_iter()
            .filter(|e| graphics(e).all(|g| drawn.contains(&g)))
            .map(|e| e.id),
    );
    ids
}

/// The graphics of `event`'s translucent pages: CharSet and index.
fn graphics(event: &schema::Event) -> impl Iterator<Item = (&str, i32)> {
    event
        .pages
        .iter()
        .filter(|p| p.translucent && !p.character_name.is_empty())
        .map(|p| (p.character_name.as_str(), p.character_index))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(translucent: bool) -> schema::EventPage {
        schema::EventPage {
            character_name: "Ghost".to_string(),
            translucent,
            move_type: schema::EventPageMoveType::from_i32(0),
            ..Default::default()
        }
    }

    fn event(id: i32, x: i32, y: i32, pages: Vec<schema::EventPage>) -> schema::Event {
        schema::Event {
            id,
            x,
            y,
            pages,
            ..Default::default()
        }
    }

    fn map(events: Vec<schema::Event>) -> schema::Map {
        schema::Map {
            width: 4,
            height: 4,
            lower_layer: vec![5000; 16],
            events,
            ..Default::default()
        }
    }

    /// A translucent page with a graphic of its own.
    fn other(name: &str) -> schema::EventPage {
        schema::EventPage {
            character_name: name.to_string(),
            ..page(true)
        }
    }

    fn command(code: i32, parameters: Vec<i32>) -> schema::EventCommand {
        schema::EventCommand {
            code: schema::EventCommandCode::from_i32(code),
            parameters,
            ..Default::default()
        }
    }

    #[test]
    fn a_still_translucent_event_stays_baked() {
        let m = map(vec![event(1, 1, 1, vec![page(true)])]);
        assert!(mixed_events(&m).is_empty());
    }

    #[test]
    fn one_that_walks_is_mixed_and_an_opaque_one_is_not() {
        let mut walks = page(true);
        walks.move_type = schema::EventPageMoveType::from_i32(1);
        let mut opaque = page(false);
        opaque.move_type = schema::EventPageMoveType::from_i32(1);
        let m = map(vec![
            event(1, 1, 1, vec![walks]),
            event(2, 2, 2, vec![opaque]),
        ]);
        assert_eq!(mixed_events(&m), BTreeSet::from([1]));
    }

    #[test]
    fn a_move_event_that_steps_mixes_its_target_and_one_that_turns_does_not() {
        // [target, frequency, repeat, skip, codes…]: 2 is a step down, 13
        // a turn.
        let mut mover = page(false);
        mover.event_commands = vec![
            command(MOVE_EVENT, vec![2, 3, 0, 0, 2]),
            command(MOVE_EVENT, vec![3, 3, 0, 0, 13]),
        ];
        let m = map(vec![
            event(1, 0, 0, vec![mover]),
            event(2, 1, 1, vec![page(true)]),
            event(3, 2, 2, vec![other("Turns")]),
        ]);
        assert_eq!(mixed_events(&m), BTreeSet::from([2]));
    }

    #[test]
    fn this_event_and_a_swap_name_their_events() {
        let mut moves_itself = page(true);
        moves_itself.event_commands = vec![command(MOVE_EVENT, vec![THIS_EVENT, 3, 0, 0, 0])];
        let mut swapper = page(false);
        swapper.event_commands = vec![command(SWAP_EVENT_LOCATIONS, vec![3, 4])];
        let m = map(vec![
            event(1, 0, 0, vec![swapper]),
            event(2, 1, 1, vec![moves_itself]),
            event(3, 2, 2, vec![page(true)]),
            event(4, 3, 3, vec![page(true)]),
        ]);
        assert_eq!(mixed_events(&m), BTreeSet::from([2, 3, 4]));
    }

    #[test]
    fn an_animated_tile_under_it_or_above_it_mixes_it() {
        let mut m = map(vec![
            event(1, 1, 1, vec![page(true)]),
            event(2, 2, 2, vec![page(true)]),
            event(3, 3, 3, vec![other("Still")]),
        ]);
        m.lower_layer[4 + 1] = 3046; // under event 1
        m.lower_layer[4 + 2] = 2000; // above event 2
        assert_eq!(mixed_events(&m), BTreeSet::from([1, 2]));
    }

    #[test]
    fn a_still_one_drawing_only_what_a_mixed_one_draws_goes_with_it() {
        let mut walks = page(true);
        walks.move_type = schema::EventPageMoveType::from_i32(1);
        let mut elsewhere = page(true);
        elsewhere.character_index = 1;
        let m = map(vec![
            event(1, 0, 0, vec![walks]),
            event(2, 1, 1, vec![page(true)]),
            event(3, 2, 2, vec![page(true), elsewhere]),
            event(4, 3, 3, vec![other("Still")]),
        ]);
        assert_eq!(mixed_events(&m), BTreeSet::from([1, 2]));
    }
}
