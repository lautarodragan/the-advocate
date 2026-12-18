//! One body for the copies of an automatic common event that came out the
//! same in many maps.
//!
//! A copy —see [`crate::common_pages`]— is compiled with each map, because
//! its pictures are the map's; but where the maps number them the same the
//! bytecode is the same too, byte for byte: Desert Nightmare's common 14,
//! in 125 maps, one copy in each one's code stream. Those are stored once,
//! as one more shared body of the cartridge, after the ones the event
//! compiler gives —`common_body_lo` in the runtime's `common_events.s`—,
//! and each map's page is an `OP_CALL` to it: three bytes. Nothing in the
//! runtime knows: a map's foreground page already calls shared bodies.
//!
//! What it runs reads the same from the cartridge as from WRAM —the slow
//! half of the cartridge takes as long as WRAM, the fast one less—, and the
//! map decompresses that much less when it loads.
//!
//! **Only the copies**, and not any page that is the same in several maps:
//! an automatic page runs in the foreground, whose call stack this uses; a
//! parallel one has none. The task
//! `identical-copies-of-a-common-event-are-stored-in-every-map` measured
//! what the rest would free.

use crate::bytecode;
use crate::fail::Result;
use rm2k_snes_bytecode::events::{
    CALL_LEVELS, OP_CALL, OP_CALL_BY, OP_CALL_PAGE, OP_DONE, OP_IF_DECISION_KEY, OP_LOCATION,
    OP_TELEPORT, OP_TELEPORT_FACING,
};
use std::collections::BTreeMap;

/// How many bodies an `OP_CALL`'s byte can name.
const BODIES_MAX: usize = 256;

/// What a called body does not do as the page itself does, or not as fast:
///
/// * a jump to another map: the page goes on there, and with a caller
///   waiting in the map left the console decompresses all of that map's
///   bytecode for the caller's `OP_DONE` —`ends_after_jump` and `tail_take`
///   in the runtime's `decompress.s` spare it only at the bottom of the
///   stack—;
/// * a call to a page of the map, whose chain nobody counts: one level more
///   could be past the stack, which skips the call;
/// * a branch on the decision key, which is no in a called frame.
const STAYS: [u8; 6] = [
    OP_TELEPORT,
    OP_TELEPORT_FACING,
    OP_LOCATION,
    OP_CALL_PAGE,
    OP_CALL_BY,
    OP_IF_DECISION_KEY,
];

/// The copies stored once: the common event each is of and its bytecode, in
/// the order of their bodies, which start at `first`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SharedCopies {
    pub bodies: Vec<(i32, Vec<u8>)>,
    first: usize,
}

impl SharedCopies {
    /// `copies` is each copy kept in a map, the common event's number and
    /// its bytecode, once per map; `bodies` how many shared bodies the
    /// cartridge already has, and `depth` the longest chain of frames they
    /// make —`Shared::depth` in the event compiler, None in a loop—, which
    /// a copy's page makes one longer.
    pub fn decide<'a>(
        copies: impl Iterator<Item = (i32, &'a [u8])>,
        bodies: usize,
        depth: Option<usize>,
    ) -> Result<SharedCopies> {
        let mut out = SharedCopies {
            bodies: Vec::new(),
            first: bodies,
        };
        // `depth` frames take `depth - 1` entries of the stack, and the
        // page under them one more.
        if depth.is_none_or(|d| d > CALL_LEVELS) {
            return Ok(out);
        }
        let mut maps: BTreeMap<(i32, &[u8]), usize> = BTreeMap::new();
        for copy in copies {
            *maps.entry(copy).or_default() += 1;
        }
        for ((common, code), maps) in maps {
            if bodies + out.bodies.len() < BODIES_MAX && pays(code.len(), maps) && calls(code)? {
                out.bodies.push((common, code.to_vec()));
            }
        }
        Ok(out)
    }

    /// The page that runs `common`'s copy `code` from its body, or None if
    /// it was not shared.
    pub fn page(&self, common: i32, code: &[u8]) -> Option<Vec<u8>> {
        let k = self
            .bodies
            .iter()
            .position(|(n, body)| *n == common && body == code)?;
        Some(vec![OP_CALL, (self.first + k) as u8, OP_DONE])
    }
}

/// Whether `size` bytes once in the cartridge, uncompressed as every shared
/// body, weigh less than in the LZ2 streams of `maps` maps: LZ2 leaves this
/// bytecode in three eighths of its size or not much more —Desert
/// Nightmare's two, in 37 and 49 hundredths—, and what stays in each map is
/// about the call.
fn pays(size: usize, maps: usize) -> bool {
    let call = 4;
    size + call * (maps + 1) < maps * size * 3 / 8
}

/// Whether a page can call `code` instead of being it: see [`STAYS`].
fn calls(code: &[u8]) -> Result<bool> {
    Ok(!bytecode::walk(code)?
        .into_iter()
        .any(|i| STAYS.contains(&code[i])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rm2k_snes_bytecode::events::OP_DELAY;

    /// A page of `n` waits, each of `frames`.
    fn waits(n: usize, frames: u8) -> Vec<u8> {
        let mut code = [OP_DELAY, frames, 0].repeat(n);
        code.push(OP_DONE);
        code
    }

    fn decide(copies: &[(i32, Vec<u8>)], bodies: usize, depth: Option<usize>) -> SharedCopies {
        SharedCopies::decide(
            copies.iter().map(|(n, c)| (*n, c.as_slice())),
            bodies,
            depth,
        )
        .unwrap()
    }

    /// The copies that are the same in enough maps are one body, after the
    /// cartridge's, and their pages call it; the one a single map numbered
    /// otherwise stays in its map.
    #[test]
    fn the_same_copy_in_many_maps_is_one_body() {
        let (same, other) = (waits(100, 1), waits(100, 2));
        let mut copies = vec![(14, same.clone()); 5];
        copies.push((14, other.clone()));
        let shared = decide(&copies, 22, Some(4));
        assert_eq!(shared.bodies, [(14, same.clone())]);
        assert_eq!(shared.page(14, &same), Some(vec![OP_CALL, 22, OP_DONE]));
        assert_eq!(shared.page(14, &other), None);
        assert_eq!(shared.page(12, &same), None);
    }

    /// Two maps, or a few bytes, weigh less compressed in each map.
    #[test]
    fn a_copy_is_shared_only_if_it_weighs_less() {
        assert!(decide(&vec![(1, waits(100, 1)); 2], 0, Some(1))
            .bodies
            .is_empty());
        assert!(decide(&vec![(1, waits(1, 1)); 200], 0, Some(1))
            .bodies
            .is_empty());
    }

    /// Nor one whose call the stack could not hold, or `OP_CALL` not name,
    /// or that jumps to another map.
    #[test]
    fn a_copy_that_cannot_be_called_stays() {
        let copies = vec![(1, waits(100, 1)); 9];
        assert_eq!(decide(&copies, 255, Some(CALL_LEVELS)).bodies.len(), 1);
        assert!(decide(&copies, 256, Some(1)).bodies.is_empty());
        assert!(decide(&copies, 0, Some(CALL_LEVELS + 1)).bodies.is_empty());
        assert!(decide(&copies, 0, None).bodies.is_empty());
        let mut jumps = vec![OP_TELEPORT, 1, 0, 0, 0, 0, 0, 0];
        jumps.extend(waits(100, 1));
        assert!(decide(&vec![(1, jumps); 9], 0, Some(1)).bodies.is_empty());
    }
}
