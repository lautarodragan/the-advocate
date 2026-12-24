"""A `CallEvent` from a map page to a shared body, and a `Teleport` in the
middle.

The parlour, map 46, from the guide —see `parlour.py`—. The caller's page
calls common event 10, *Tape* —a box and a choice, with nothing of the
map—, and then turns on 2043. The common is not pasted into the page: it
is an `OP_CALL` to its body, which lives in the cartridge, and the page
that called stays below in the call stack, with its pointer to the map's
bytecode in the WRAM.

With the body still running, a parallel page jumps to another map: the
parlour's clock, which the caller sets going before it calls, sends the
hero to the back room, map 47. It is due three seconds in, with the choice
open, and waits for it, as RM2k's does; the tape chosen, the body waits one
more and the clock jumps then. (It turns its switch off after its `Teleport`:
before, its page would be gone while it waits, in RM2k as here.) Until 2026-12-19 it jumped under the choice. And the porter does the same the other way:
its page first jumps to the back room itself —so it is carried, the map's
bytecode copied to `CODE_CARRY` before the new map's lands where it was—,
calls the common there, and the back room's clock sends them back to the
parlour. The frame moves in the first and stays where it is in the
second, and in both the map being carried is its own. The new map's
bytecode lands where the bytecode of the page that called was, so
`code_carry_before` has to move **the stack's frames too** to
`CODE_CARRY`, not only the cursor on top —which is in the cartridge and
does not move—. Then the common returns and the page has to go on: 2043, or 2046 for the porter, turned on.

Red, without looking at the stack's frames: the return reads the new
map's bytecode, and the page's last switch is not turned on. These were A
Blurred Line's `test_shared_call.py`, over its common event 43 and a jump
the test wrote into the RAM, until 2026-11-30: no common of that game that
is shared jumps, and none of its parallels jumps while one is open.
"""

import pytest

from carried import from_wram
from parlour import BACK_ROOM, PARLOUR, arrive, talk, walk_to

TAPE = 2042         # the one the first option turns on, the workout tape
# Who calls, where they stand to be talked to, where the clock sends the
# hero, the switch their page turns on after the call, and whether its
# frame is already in `CODE_CARRY` before the jump.
CASES = {
    "at-home": ((16, 7), BACK_ROOM, 2043, False),
    "carried": ((18, 7), PARLOUR, 2046, True),
}


def carried(sess):
    """Whether the call stack's frame points into `CODE_CARRY`, and where."""
    frame = sess.console.ram(sess.symbol("call_stack") & 0x1FFFF, 3)
    address = (frame[2] << 16) | (frame[1] << 8) | frame[0]
    carry = sess.symbol("CODE_CARRY")
    return carry <= address < carry + sess.symbol("LZ2_CAP_CODE"), address


@pytest.mark.parametrize("case", list(CASES))
def test_the_calling_page_goes_on_after_the_jump(core, case):
    where, jumped_to, end, already = CASES[case]
    from_wram(PARLOUR)
    sess = arrive(core)
    walk_to(sess, *where)
    talk(sess)
    sess.until("the tape's choice", lambda: sess.byte("pick_active")
               and sess.box_up(), 600)
    before = sess.map_()
    depth = sess.byte("call_depth")
    assert depth == 1, (
        "the page had to call common 10, not paste it: the stack has %d"
        % depth)
    assert carried(sess)[0] == already, (
        "before the jump the frame is at $%06X" % carried(sess)[1])
    sess.run(240)
    assert sess.map_() == before and sess.byte("pick_active"), (
        "the clock did not wait for the choice")
    sess.press("a")
    sess.until("the clock's jump", lambda: sess.map_() != before, 60)
    assert sess.map_() == jumped_to
    assert sess.byte("call_depth") == 1, "the common was over before the jump"
    moved, address = carried(sess)
    assert moved, (
        "the frame of the page that called did not move to CODE_CARRY: $%06X"
        % address)
    for _ in range(600):
        if not sess.running_a_page():
            break
        if sess.box_up():
            sess.press("a")
        else:
            sess.advance()
    assert sess.switch(TAPE), "the choice did not run"
    assert sess.switch(end), (
        "the page that called did not go on after the jump: %d was not "
        "turned on" % end)
