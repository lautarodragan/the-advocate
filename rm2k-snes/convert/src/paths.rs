//! Where a list of commands can go on to from each of its commands: its
//! branches, its loops and its labels, for the walks that follow a page
//! —[`crate::together`] and [`crate::message_frames`]—.

use crate::game::Command;
use rm2k_snes_events::codes::*;

/// The markers the bodies of a command start with and the one they end with,
/// at its own indent, if it has bodies. A `ConditionalBranch`'s first has
/// none.
fn markers(code: i32) -> Option<(&'static [i32], i32)> {
    Some(match code {
        COND_BRANCH => (&[COND_ELSE], COND_END),
        SHOW_CHOICE => (&[SHOW_CHOICE_OPTION], SHOW_CHOICE_END),
        ENEMY_ENCOUNTER => (
            &[VICTORY_HANDLER, ESCAPE_HANDLER, DEFEAT_HANDLER],
            END_BATTLE,
        ),
        OPEN_SHOP => (&[SHOP_TRANSACTION, SHOP_NO_TRANSACTION], SHOP_END),
        SHOW_INN => (&[INN_STAY, INN_NO_STAY], INN_END),
        _ => return None,
    })
}

/// The marker that closes the bodies a marker starts one of.
fn closes(code: i32) -> Option<i32> {
    [
        COND_BRANCH,
        SHOW_CHOICE,
        ENEMY_ENCOUNTER,
        OPEN_SHOP,
        SHOW_INN,
    ]
    .into_iter()
    .filter_map(markers)
    .find(|(bodies, _)| bodies.contains(&code))
    .map(|(_, close)| close)
}

/// Where each command can go on to; the list's length is its end. **A
/// command with bodies goes into each, past its marker**, so a marker is
/// only come to from the end of the body before it, and goes to the close:
/// what one side of a branch did is never followed into the other.
pub fn next_of(commands: &[Command]) -> Vec<Vec<usize>> {
    let end = commands.len();
    // The places at `indent` from `i` on, up to where a lower one ends it.
    let beside = |i: usize, indent: i32| {
        (i + 1..end)
            .take_while(move |&k| commands[k].indent >= indent)
            .filter(move |&k| commands[k].indent == indent)
    };
    (0..end)
        .map(|i| {
            let c = &commands[i];
            if let Some((bodies, close)) = markers(c.code) {
                let mut to = Vec::new();
                let mut closed = None;
                for k in beside(i, c.indent) {
                    if commands[k].code == close {
                        closed = Some(k);
                        break;
                    }
                    if bodies.contains(&commands[k].code) {
                        to.push(k + 1);
                    }
                }
                // A battle or a shop with no bodies has no close either, and
                // what comes next may be another's.
                let Some(closed) = closed else {
                    return vec![i + 1];
                };
                if c.code == COND_BRANCH {
                    if to.is_empty() {
                        to.push(closed);
                    }
                    to.insert(0, i + 1);
                } else if to.is_empty() {
                    to.push(closed);
                }
                return to;
            }
            if let Some(close) = closes(c.code) {
                let at = beside(i, c.indent).find(|&k| commands[k].code == close);
                return vec![at.unwrap_or(i + 1)];
            }
            match c.code {
                JUMP_TO_LABEL => {
                    // The first of that number, as RM2k looks for it.
                    let label = c.parameters.first();
                    let at = (0..end).find(|&k| {
                        commands[k].code == LABEL && commands[k].parameters.first() == label
                    });
                    vec![at.unwrap_or(i + 1)]
                }
                END_LOOP => {
                    let start = (0..i)
                        .rev()
                        .find(|&k| commands[k].code == LOOP && commands[k].indent == c.indent);
                    vec![start.unwrap_or(i + 1)]
                }
                // Out of the loop it is in, at a lower indent.
                BREAK_LOOP => {
                    let out = (i + 1..end)
                        .find(|&k| commands[k].code == END_LOOP && commands[k].indent < c.indent);
                    vec![out.map_or(end, |k| k + 1)]
                }
                END_EVENT_PROCESSING => vec![end],
                // Nothing comes after: the next game starts with no picture.
                GAME_OVER | RETURN_TO_TITLE => Vec::new(),
                _ => vec![i + 1],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(commands: &[(i32, i32)]) -> Vec<Vec<usize>> {
        let commands: Vec<Command> = commands
            .iter()
            .map(|&(code, indent)| Command {
                code,
                indent,
                string: String::new(),
                parameters: vec![1],
            })
            .collect();
        next_of(&commands)
    }

    /// Each side goes to the close, and none into the other.
    #[test]
    fn a_branch_s_sides_are_apart() {
        let to = next(&[
            (COND_BRANCH, 0),
            (WAIT, 1),
            (COND_ELSE, 0),
            (WAIT, 1),
            (COND_END, 0),
        ]);
        assert_eq!(to, [vec![1, 3], vec![2], vec![4], vec![4], vec![5]]);
        let to = next(&[(COND_BRANCH, 0), (WAIT, 1), (COND_END, 0)]);
        assert_eq!(to, [vec![1, 2], vec![2], vec![3]]);
        let to = next(&[
            (SHOW_CHOICE, 0),
            (SHOW_CHOICE_OPTION, 0),
            (WAIT, 1),
            (SHOW_CHOICE_OPTION, 0),
            (WAIT, 1),
            (SHOW_CHOICE_END, 0),
        ]);
        assert_eq!(to[0], [2, 4]);
        assert_eq!((&to[2], &to[3]), (&vec![3], &vec![5]));
    }

    /// A battle with no handlers does not take another's.
    #[test]
    fn a_battle_with_no_bodies_goes_on() {
        assert_eq!(next(&[(ENEMY_ENCOUNTER, 0), (WAIT, 0)])[0], [1]);
    }

    /// A loop is left by its break alone.
    #[test]
    fn a_loop_comes_back_and_its_break_leaves() {
        let to = next(&[
            (LOOP, 0),
            (COND_BRANCH, 1),
            (BREAK_LOOP, 2),
            (COND_END, 1),
            (END_LOOP, 0),
            (WAIT, 0),
        ]);
        assert_eq!((&to[2], &to[4]), (&vec![5], &vec![0]));
    }
}
