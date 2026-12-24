"""A page that goes on for a few straight commands after its `Teleport`
carries only those bytes, not its map's whole bytecode.

The parlour's porter, map 46: its page jumps to the back room, map 47, and
then turns 2045 on, calls common event 10 —the tape's box and choice— and
turns 2046 on. Until 2026-12-15 the console carried such a page by
decompressing the parlour's whole bytecode stream into `CODE_CARRY` at the
end of the load —`code_carry_after`, in the runtime's `decompress.s`—, to
run those three commands. Now the compiler gives each `Teleport` the length
of the straight run behind it, up to the page's `OP_DONE`, and the runtime
copies just those bytes before the load and puts them back after, where
they would have been decompressed: see "a short tail, carried alone"
there.

**What it asks**: that on the back room, with the porter's page inside the
call it made after the jump, the bytes of `CODE_CARRY` before where its
cursor was are not the porter's `Teleport` —only the tail went—, that the
call's frame points into `CODE_CARRY` anyway, and that the page goes on to
2046 when the choice is taken.

Seen red with the runtime and the compiler before the change: the porter's
`Teleport` is at the head of its page in `CODE_CARRY`, the whole stream
decompressed.

What it does not ask: the parlour's clock jumping back while the call is
open —`test_shared_call.py`, whose "carried" case starts from here and has
the whole stream decompressed then, since the call stack is not empty—.
"""

from carried import from_wram
from parlour import BACK_ROOM, PARLOUR, arrive, talk, walk_to

PORTER = (18, 7)
TAPE = 2042         # the choice's first option
AFTER = 2046        # the porter's page, after the call
TELEPORT_TO_BACK_ROOM_XY = bytes([10, 0, 7, 0])   # its x and y, words


def test_a_door_s_short_tail_is_carried_alone(core):
    from_wram(PARLOUR)
    sess = arrive(core)
    walk_to(sess, *PORTER)
    talk(sess)
    sess.until("the tape's choice on the back room",
               lambda: sess.map_() == BACK_ROOM and sess.byte("pick_active")
               and sess.box_up(), 900)
    frame = sess.console.ram(sess.symbol("call_stack") & 0x1FFFF, 3)
    address = (frame[2] << 16) | (frame[1] << 8) | frame[0]
    carry = sess.symbol("CODE_CARRY")
    assert carry <= address < carry + sess.symbol("LZ2_CAP_CODE"), (
        "the porter's page is not in CODE_CARRY: its frame is at $%06X"
        % address)
    head = bytes(sess.console.ram(address & 0x1FFFF, 32))
    teleport = sess.symbol("OP_TELEPORT")
    whole = any(head[i] == teleport
                and head[i + 3:i + 7] == TELEPORT_TO_BACK_ROOM_XY
                for i in range(len(head) - 7))
    assert not whole, (
        "the porter's Teleport is in CODE_CARRY: the parlour's whole "
        "bytecode was decompressed to carry a three-command tail")
    sess.press("a")
    for _ in range(600):
        if not sess.running_a_page():
            break
        if sess.box_up():
            sess.press("a")
        else:
            sess.advance()
    assert sess.switch(TAPE), "the choice did not run"
    assert sess.switch(AFTER), (
        "the porter's page did not go on after its call: %d was not turned "
        "on" % AFTER)
