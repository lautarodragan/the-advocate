//! A picture of `ShowPicture`: what RM2k does to the file before putting it
//! on the screen.
//!
//! easyrpg's `Game_Pictures` and `Sprite_Picture`.

use std::collections::{BTreeMap, BTreeSet};

/// The opacity, out of 255, of a picture drawn at `top_trans` percent of
/// transparency: `Sprite_Picture`'s `255 * (100 - trans) / 100`, rounded
/// down. RM2k's editor keeps the value between 0 and 100.
pub fn opacity(top_trans: i32) -> u8 {
    (255 * (100 - top_trans.clamp(0, 100)) / 100) as u8
}

/// The event command codes [`Up`] reads.
const SHOW_PICTURE: i32 = 11110;
const ERASE_PICTURE: i32 = 11130;
const LABEL: i32 = 12110;
const LOOP: i32 = 12210;

/// What a page did with each picture on its way to a command, walking it
/// from the start: the ones it took down, and the ones it put up and by
/// which name. **Nothing a branch decides is taken for granted**: what was
/// done in one counts in that branch alone —the commands after it at the
/// branch's indent or further in—, and after it a picture the branch changed
/// is one nobody knows of, whatever it was before. Nor what a page can come
/// back to: a loop and a label forget all that came before, since they are
/// reached from further on too. What a called event does is not read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Up(Vec<Done>);

/// The last thing done to a picture at an indent.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Done {
    number: i32,
    indent: i32,
    /// The name it was shown by; `None`, erased.
    shown: Option<String>,
}

impl Up {
    /// The page goes through a command: its code, its indent, its string and
    /// its parameters.
    pub fn passes(&mut self, code: i32, indent: i32, string: &str, parameters: &[i32]) {
        let (left, mut still): (Vec<Done>, Vec<Done>) =
            self.0.drain(..).partition(|d| d.indent > indent);
        // What the branches just left did to a picture, unless it is what it
        // already was, is not known to have been done.
        still.retain(|d| {
            left.iter()
                .all(|l| l.number != d.number || l.shown == d.shown)
        });
        self.0 = still;
        let shown = match code {
            LABEL | LOOP => return self.0.clear(),
            SHOW_PICTURE => Some(string.to_lowercase()),
            ERASE_PICTURE => None,
            _ => return,
        };
        if let Some(&number) = parameters.first() {
            // What it was outside this branch is kept, to compare with.
            self.0.retain(|d| d.number != number || d.indent < indent);
            self.0.push(Done {
                number,
                indent,
                shown,
            });
        }
    }

    fn last(&self, number: i32) -> Option<&Done> {
        self.0.iter().rev().find(|d| d.number == number)
    }

    /// Whether the page took picture `number` down.
    pub fn erased(&self, number: i32) -> bool {
        self.last(number).is_some_and(|d| d.shown.is_none())
    }

    /// Whether the page put picture `number` up by `name`, whatever the case.
    pub fn shown(&self, number: i32, name: &str) -> bool {
        self.last(number)
            .and_then(|d| d.shown.as_ref())
            .is_some_and(|s| *s == name.to_lowercase())
    }

    /// What is known of every picture: the numbers it took down, and the
    /// ones it put up, each with its name in lowercase.
    pub fn done(&self) -> (BTreeSet<i32>, BTreeMap<i32, String>) {
        let (mut erased, mut shown) = (BTreeSet::new(), BTreeMap::new());
        // In order, so that the last thing done to a number is what counts.
        for d in &self.0 {
            erased.remove(&d.number);
            shown.remove(&d.number);
            match &d.shown {
                Some(name) => {
                    shown.insert(d.number, name.clone());
                }
                None => {
                    erased.insert(d.number);
                }
            }
        }
        (erased, shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn erase(up: &mut Up, indent: i32, number: i32) {
        up.passes(ERASE_PICTURE, indent, "", &[number]);
    }

    fn show(up: &mut Up, indent: i32, number: i32, name: &str) {
        up.passes(SHOW_PICTURE, indent, name, &[number]);
    }

    #[test]
    fn an_erase_holds_until_the_show_and_inside_its_branch() {
        let mut up = Up::default();
        erase(&mut up, 0, 1);
        erase(&mut up, 1, 2);
        up.passes(0, 1, "", &[]);
        assert!(up.erased(1) && up.erased(2));
        // The branch's else, at its indent: the second was the branch's.
        up.passes(0, 0, "", &[]);
        up.passes(0, 1, "", &[]);
        assert!(up.erased(1) && !up.erased(2));
        show(&mut up, 1, 1, "Roof");
        assert!(!up.erased(1) && up.shown(1, "roof"));
    }

    #[test]
    fn a_picture_a_branch_changes_is_not_known_after_it() {
        let mut up = Up::default();
        show(&mut up, 0, 1, "Dark");
        show(&mut up, 0, 2, "Lamp");
        show(&mut up, 0, 3, "Roof");
        show(&mut up, 1, 1, "Light");
        show(&mut up, 1, 2, "Lamp");
        erase(&mut up, 1, 3);
        assert!(up.shown(1, "Light") && up.erased(3));
        up.passes(0, 0, "", &[]);
        // Neither the one before it nor the branch's; the same one is.
        assert!(!up.shown(1, "Dark") && !up.shown(1, "Light") && !up.erased(1));
        assert!(!up.shown(3, "Roof") && !up.erased(3));
        assert!(up.shown(2, "Lamp"));
        let known = (BTreeSet::new(), BTreeMap::from([(2, "lamp".to_string())]));
        assert_eq!(up.done(), known);
        erase(&mut up, 0, 2);
        assert_eq!(up.done(), (BTreeSet::from([2]), BTreeMap::new()));
    }

    #[test]
    fn what_came_before_a_loop_or_a_label_is_not_known_in_it() {
        for code in [LOOP, LABEL] {
            let mut up = Up::default();
            show(&mut up, 0, 1, "Dark");
            erase(&mut up, 0, 2);
            up.passes(code, 0, "", &[1]);
            assert!(!up.shown(1, "Dark") && !up.erased(2));
            show(&mut up, 1, 1, "Light");
            assert!(up.shown(1, "Light"));
        }
    }
}
