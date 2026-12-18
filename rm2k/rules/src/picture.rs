//! A picture of `ShowPicture`: what RM2k does to the file before putting it
//! on the screen.
//!
//! easyrpg's `Game_Pictures` and `Sprite_Picture`.

use std::collections::BTreeSet;

/// The opacity, out of 255, of a picture drawn at `top_trans` percent of
/// transparency: `Sprite_Picture`'s `255 * (100 - trans) / 100`, rounded
/// down. RM2k's editor keeps the value between 0 and 100.
pub fn opacity(top_trans: i32) -> u8 {
    (255 * (100 - top_trans.clamp(0, 100)) / 100) as u8
}

/// `ShowPicture`'s and `ErasePicture`'s event command codes.
const SHOW_PICTURE: i32 = 11110;
const ERASE_PICTURE: i32 = 11130;

/// Which pictures a page took down on its way to a command: the ones it
/// erased and did not show again, walking it from the start. One erased in a
/// branch counts in that branch alone —the commands after it at the branch's
/// indent or further in—, since nobody knows whether the page went through
/// it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Erased(Vec<(i32, i32)>);

impl Erased {
    /// The page goes through a command: its code, its indent and its
    /// parameters.
    pub fn passes(&mut self, code: i32, indent: i32, parameters: &[i32]) {
        self.0.retain(|&(_, at)| at <= indent);
        match (code, parameters.first()) {
            (ERASE_PICTURE, Some(&number)) => {
                self.0.push((number, indent));
            }
            (SHOW_PICTURE, Some(&number)) => self.0.retain(|&(n, _)| n != number),
            _ => {}
        }
    }

    /// Whether picture `number` is one of them.
    pub fn has(&self, number: i32) -> bool {
        self.0.iter().any(|&(n, _)| n == number)
    }

    /// All of them, in order, once each.
    pub fn numbers(&self) -> BTreeSet<i32> {
        self.0.iter().map(|&(n, _)| n).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_erase_holds_until_the_show_and_inside_its_branch() {
        let mut e = Erased::default();
        e.passes(ERASE_PICTURE, 0, &[1]);
        e.passes(ERASE_PICTURE, 1, &[2]);
        e.passes(0, 1, &[]);
        assert!(e.has(1) && e.has(2));
        // The branch's else, at its indent: the second was the branch's.
        e.passes(0, 0, &[]);
        e.passes(0, 1, &[]);
        assert!(e.has(1) && !e.has(2));
        assert_eq!(e.numbers(), BTreeSet::from([1]));
        e.passes(SHOW_PICTURE, 1, &[1]);
        assert!(!e.has(1));
    }
}
