"""`JumpToLabel` into a body that is not the last of its block.

RM2k keeps no stack of open blocks, only one number per indent, which the
body that was chosen clears on its way in. A jump from inside a body finds it
clear, so at the end of the body it lands in, the block's others are skipped;
see `rm2k/rules/src/leftovers.rs`. A jump that may find it set does not
compile, which is the event compiler's test and not one of here.

`jump-into-a-body` asks nothing of the player, and each of its variables
adds 1 where the jump lands and more wherever it should not go on to:

* 2680, from a branch's body into the next branch's true body, with an
  `else` below;
* 2681, from a branch's `else` into its own true body;
* 2682, two jumps from two blocks to one label, and a third one back to
  the top between them;
* 2683, three times round a label in a loop, out of a deeper block;
* 2684, from two blocks deep into two blocks deep in another;
* 2685, into a battle's victory, with no battle: The Way's tutorial.

`jump-between-options` is a choice of three, with another inside the first
option and a cancel branch: "Two" jumps into the first option's first, which
is Ib's flower, and B's branch to "Two".

**The numbers are RPG_RT's**: the same two pages ran under Wine on
2026-12-18, in The Frozen World's, and left these. Until that day a page with
a jump like these was left out whole; seen red then, with no variable
written.
"""

import pytest

from play import choice_ready, choose, playing

DONE, CHOSEN = 2440, 2441
FIRST, BY_OPTION = 2680, 2686


def test_the_jumps_into_a_body_skip_the_others(core):
    sess = playing(core, "jump-into-a-body")
    sess.until("the case over", lambda: sess.switch(DONE), 300)
    left = [sess.variable(FIRST + k) for k in range(6)]
    assert left == [1, 11, 1102, 3, 101, 1]


@pytest.mark.parametrize("picks, left", [
    ((0, 0), 1), ((0, 1), 10), ((1,), 101), ((2,), 1000), ((), 10101)],
    ids=["one-four", "one-five", "two", "three", "cancel"])
def test_the_jumps_between_a_choices_options(core, picks, left):
    sess = playing(core, "jump-between-options")
    for option in picks:
        choose(sess, option)
    if not picks:
        sess.until("the choice", lambda: choice_ready(sess), 600)
        sess.press("b")
    sess.until("the case over", lambda: sess.switch(CHOSEN), 300)
    assert sess.variable(BY_OPTION) == left
