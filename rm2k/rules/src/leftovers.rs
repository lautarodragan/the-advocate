//! What a page left in RM2k's sub-indices, at each of its commands: whether
//! a body that a `JumpToLabel` entered is followed by its block's others.
//!
//! RM2k keeps no stack of open blocks. It keeps **one number per indent** for
//! each event running —`subcommand_path` in the save, easyrpg's
//! `GetSubcommandIndex`—: which of its arms a block picked. What opens the
//! block writes it, an arm whose number it is **clears it and runs**, and any
//! other arm is skipped. So at the end of a body that was entered by its
//! block, the number is clear and the arms below are skipped, whatever they
//! are; a branch whose question holds writes it clear at once. But nothing is
//! written by a jump: a body entered by one ends with whatever the last block
//! at that indent left, and that is what decides there.
//!
//! It is clear, then, if the jump comes **from inside a body at that
//! indent**, of the same block or of any other: that body cleared it, and
//! nothing inside it can write it. It is not if it comes past a branch that
//! was false and had no `else`, which leaves the `else`'s number for whoever
//! finds it: the `else` of the block jumped into runs after its true body.
//! And a body that was itself jumped into may carry that along to the next,
//! so every way through the page has to be followed, not only the jump.
//!
//! **RPG_RT was asked**, on 2026-12-18 with The Frozen World's, under Wine: a
//! jump from a sibling's body, one between bodies of one block, one past a
//! false branch without `else`, and one between bodies of a block that was
//! itself jumped into with that leftover, whose `else` then runs a second
//! time. Each did what easyrpg's source says.
//!
//! **An indent nothing wrote yet is the one place they part**: easyrpg says it
//! is clear, and RPG_RT reads the memory its list grew into. There, after a
//! common event that had left `else`s at nine indents, the next one found an
//! `else` at an indent it had never been in. So [`Leftover::Unwritten`] is
//! said apart, and whoever asks decides.

use crate::whereabouts::{is_arm, is_branch, ways, Line, BLOCKS};
use std::collections::VecDeque;

/// What the number of an indent may be, from the one that says most to the
/// one that says least: of two ways to a command, the later one counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Leftover {
    /// None: every arm is skipped.
    Clear,
    /// Nothing wrote it since the page started.
    Unwritten,
    /// The number of an arm its block did not have.
    Arm,
}

/// What each command of a page finds in the sub-indices: see the module.
#[derive(Clone, Debug)]
pub struct Leftovers<'a> {
    lines: &'a [Line],
    /// What each command finds, by indent: none if nothing reaches it. What
    /// ends a body opens no block, so it leaves what it found.
    found: Vec<Option<Vec<Leftover>>>,
}

impl<'a> Leftovers<'a> {
    /// Follows every way through a page: see [`crate::whereabouts`].
    pub fn of(lines: &'a [Line]) -> Leftovers<'a> {
        let next = ways(lines);
        let deepest = lines.iter().map(|l| l.indent.max(0)).max().unwrap_or(0) as usize;
        let mut found: Vec<Option<Vec<Leftover>>> = vec![None; lines.len() + 1];
        found[0] = Some(vec![Leftover::Unwritten; deepest + 1]);
        let mut pending = VecDeque::from([0]);
        while let Some(i) = pending.pop_front() {
            if i == lines.len() {
                continue;
            }
            for &to in &next[i] {
                let mut path = found[i].clone().expect("only what is reached is pending");
                if let Some(left) = written(lines, i, to) {
                    path[lines[i].indent.max(0) as usize] = left;
                }
                let grown = match &mut found[to] {
                    None => {
                        found[to] = Some(path);
                        true
                    }
                    Some(before) => {
                        let mut grown = false;
                        for (b, &p) in before.iter_mut().zip(&path) {
                            grown |= p > *b;
                            *b = p.max(*b);
                        }
                        grown
                    }
                };
                if grown {
                    pending.push_back(to);
                }
            }
        }
        found.truncate(lines.len());
        Leftovers { lines, found }
    }

    /// What a body that ends where `arm` starts —the index of an `else`, an
    /// option, a battle's handler— leaves to it: if it is clear, `arm` and the
    /// ones below it are skipped, as they are where nothing gets to the end of
    /// the body. None if `arm` is not an arm.
    pub fn at(&self, arm: usize) -> Option<Leftover> {
        let line = self.lines.get(arm).filter(|l| is_arm(l))?;
        Some(match arm.checked_sub(1).map(|last| &self.found[last]) {
            Some(Some(path)) => path[line.indent.max(0) as usize],
            _ => Leftover::Clear,
        })
    }

    /// Whether two commands are in two bodies of one block: between them, at
    /// the indent where they part, there is nothing but arms.
    pub fn in_one_block(&self, a: usize, b: usize) -> bool {
        let between = &self.lines[a.min(b)..=a.max(b)];
        let indent = between.iter().map(|l| l.indent).min().unwrap_or(0);
        between.iter().filter(|l| l.indent == indent).all(is_arm)
            && self.lines[a].indent > indent
            && self.lines[b].indent > indent
    }
}

/// What command `i` writes at its indent if the page goes on to `to`, if it
/// opens a block.
fn written(lines: &[Line], i: usize, to: usize) -> Option<Leftover> {
    let line = &lines[i];
    let block = BLOCKS.iter().find(|b| b.0 == line.code)?;
    let picked = lines
        .get(to)
        .is_some_and(|l| l.indent == line.indent && block.1.contains(&l.code));
    // A branch that holds goes on to its body. One that does not and has no
    // `else` goes to its end, and leaves the number there.
    let has_else = || {
        lines[i + 1..]
            .iter()
            .find(|l| l.indent <= line.indent)
            .is_some_and(|l| l.indent == line.indent && block.1.contains(&l.code))
    };
    let closes = lines.get(to).is_none_or(|l| l.indent <= line.indent);
    let holds = is_branch(line.code) && (!closes || has_else());
    Some(if picked || holds {
        Leftover::Clear
    } else {
        Leftover::Arm
    })
}

#[cfg(test)]
mod tests {
    use super::Leftover::{Arm, Clear, Unwritten};
    use super::*;

    const CHOICE: i32 = 10140;
    const OPTION: i32 = 20140;
    const CHOICE_END: i32 = 20141;
    const BATTLE: i32 = 10710;
    const BRANCH: i32 = 12010;
    const ELSE: i32 = 22010;
    const END: i32 = 22011;
    const LABEL: i32 = 12110;
    const JUMP: i32 = 12120;
    const LOOP: i32 = 12210;
    const BREAK: i32 = 12220;
    const END_LOOP: i32 = 22210;
    const STOP: i32 = 12310;

    /// A page of indents, codes and numbers.
    fn lines(page: &[(i32, i32, i32)]) -> Vec<Line> {
        page.iter()
            .map(|&(indent, code, number)| Line {
                code,
                indent,
                number,
            })
            .collect()
    }

    /// What the arm at `arm` finds.
    fn at(page: &[(i32, i32, i32)], arm: usize) -> Option<Leftover> {
        Leftovers::of(&lines(page)).at(arm)
    }

    /// A branch with label 1 in its true body and an `else`, its `else` the
    /// fourth of its commands.
    const JUMPED_INTO: [(i32, i32, i32); 6] = [
        (0, BRANCH, 0),
        (1, LABEL, 1),
        (1, 0, 0),
        (0, ELSE, 0),
        (1, 0, 0),
        (0, END, 0),
    ];

    /// The page, and where its [`JUMPED_INTO`]'s `else` is.
    fn into(before: &[(i32, i32, i32)]) -> (Vec<(i32, i32, i32)>, usize) {
        let page = [before, &JUMPED_INTO].concat();
        (page, before.len() + 3)
    }

    #[test]
    fn without_jumps_every_arm_is_skipped() {
        let (page, arm) = into(&[]);
        assert_eq!(at(&page, arm), Some(Clear));
        // After a false branch without `else` too: the next one writes.
        let (page, arm) = into(&[(0, BRANCH, 0), (1, 0, 0), (0, END, 0)]);
        assert_eq!(at(&page, arm), Some(Clear));
        // What is not an arm is not skipped.
        assert_eq!(at(&page, arm - 1), None);
    }

    #[test]
    fn a_jump_from_inside_a_body_at_that_indent_finds_it_clear() {
        // From another block's, which is the one most pages have.
        let (page, arm) = into(&[(0, BRANCH, 0), (1, JUMP, 1), (0, END, 0)]);
        assert_eq!(at(&page, arm), Some(Clear));
        // And from two blocks deep in it.
        let (page, arm) = into(&[
            (0, BRANCH, 0),
            (1, BRANCH, 0),
            (1, ELSE, 0),
            (2, JUMP, 1),
            (1, END, 0),
            (0, END, 0),
        ]);
        assert_eq!(at(&page, arm), Some(Clear));
    }

    #[test]
    fn a_jump_past_a_false_branch_finds_its_else() {
        let (page, arm) = into(&[(0, BRANCH, 0), (1, 0, 0), (0, END, 0), (0, JUMP, 1)]);
        assert_eq!(at(&page, arm), Some(Arm));
        // Not if the branch had one.
        let (page, arm) = into(&[
            (0, BRANCH, 0),
            (1, 0, 0),
            (0, ELSE, 0),
            (1, 0, 0),
            (0, END, 0),
            (0, JUMP, 1),
        ]);
        assert_eq!(at(&page, arm), Some(Clear));
        // A battle whose outcome has no handler leaves it as well.
        let (page, arm) = into(&[
            (0, BATTLE, 0),
            (0, 20710, 0),
            (1, 0, 0),
            (0, 20713, 0),
            (0, JUMP, 1),
        ]);
        assert_eq!(at(&page, arm), Some(Arm));
        // One of two jumps that finds it is enough.
        let (page, arm) = into(&[
            (0, BRANCH, 0),
            (1, JUMP, 1),
            (0, END, 0),
            (0, BRANCH, 0),
            (1, 0, 0),
            (0, END, 0),
            (0, JUMP, 1),
        ]);
        assert_eq!(at(&page, arm), Some(Arm));
    }

    #[test]
    fn a_jump_between_bodies_finds_what_its_own_was_entered_with() {
        let between = [
            (0, BRANCH, 0),
            (1, LABEL, 1),
            (1, 0, 0),
            (0, ELSE, 0),
            (1, LABEL, 2),
            (1, JUMP, 1),
            (0, END, 0),
        ];
        assert_eq!(at(&between, 3), Some(Clear));
        // The `else` jumped into with the leftover of a false branch.
        let dirty = [
            &[(0, BRANCH, 0), (1, 0, 0), (0, END, 0), (0, JUMP, 2)],
            &between[..],
        ]
        .concat();
        assert_eq!(at(&dirty, 7), Some(Arm));
    }

    #[test]
    fn an_indent_nothing_wrote_is_said_apart() {
        let (page, arm) = into(&[(0, JUMP, 1)]);
        assert_eq!(at(&page, arm), Some(Unwritten));
        // Ib's flower: from a choice's option into one of a choice inside
        // another.
        let page = [
            (0, CHOICE, 0),
            (0, OPTION, 0),
            (1, CHOICE, 0),
            (1, OPTION, 0),
            (2, LABEL, 1),
            (1, OPTION, 1),
            (2, 0, 0),
            (1, CHOICE_END, 0),
            (0, OPTION, 1),
            (1, JUMP, 1),
            (0, CHOICE_END, 0),
        ];
        assert_eq!(at(&page, 5), Some(Unwritten));
        assert_eq!(at(&page, 8), Some(Clear));
    }

    #[test]
    fn two_bodies_of_one_block_are_told_from_two_blocks() {
        let page = lines(&[
            (0, BRANCH, 0),
            (1, BRANCH, 0),
            (2, 0, 0),
            (1, END, 0),
            (0, ELSE, 0),
            (1, 0, 0),
            (0, END, 0),
            (0, BRANCH, 0),
            (1, 0, 0),
            (0, END, 0),
        ]);
        let page = Leftovers::of(&page);
        assert!(page.in_one_block(5, 2));
        assert!(page.in_one_block(2, 5));
        // The same body, another block, and from the block's own indent.
        assert!(!page.in_one_block(2, 2));
        assert!(!page.in_one_block(1, 2));
        assert!(!page.in_one_block(5, 8));
        assert!(!page.in_one_block(0, 5));
    }

    #[test]
    fn a_loop_brings_back_what_its_turn_left() {
        let page = |last: &[(i32, i32, i32)]| {
            [
                &[
                    (0, LOOP, 0),
                    (1, BRANCH, 0),
                    (2, LABEL, 1),
                    (1, ELSE, 0),
                    (2, 0, 0),
                    (1, END, 0),
                    (1, BRANCH, 0),
                    (2, BREAK, 0),
                ],
                last,
                &[(1, JUMP, 1), (0, END_LOOP, 0)],
            ]
            .concat()
        };
        assert_eq!(at(&page(&[(1, END, 0)]), 3), Some(Arm));
        assert_eq!(
            at(&page(&[(1, ELSE, 0), (2, 0, 0), (1, END, 0)]), 3),
            Some(Clear)
        );
    }

    #[test]
    fn a_body_nothing_gets_to_the_end_of_is_followed_by_nothing() {
        let page = [
            (0, JUMP, 1),
            (0, BRANCH, 0),
            (1, LABEL, 1),
            (1, STOP, 0),
            (1, 0, 0),
            (0, ELSE, 0),
            (1, 0, 0),
            (0, END, 0),
        ];
        assert_eq!(at(&page, 5), Some(Clear));
    }
}
