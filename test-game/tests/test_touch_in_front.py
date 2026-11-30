"""A touch event on the hero's layer is triggered from the cell in front.

The wings' keeper stands on the hero's layer and his first page is
**touch**: "Sorry, I'm just closing up.", which turns switch 1915 on, and
only with it his second page, an ordinary one. In RM2k an event like that
is never stepped on —it blocks the way—, but it is triggered from in front
in two ways: with A, which `CheckActionEvent` first looks for among the
touch ones of the cell in front, and by **bumping into it**,
`CheckEventTriggerThere` after a `Move` that did not advance.

It was A Blurred Line's `tests/rpgmaker/test_touch_head_on.py`, in the
ports, until 2026-11-30: the shop owner of its map 348, which no
playthrough reaches. Measured in the original with Wine on 2026-10-05:
one step up and A, or the arrow held against him, and in both cases he
said his line. The event compiler had left those pages without code, and
he was not triggered either way.
"""

from play import boot, close_the_boxes, go_to, step

WINGS = 58
# Below the keeper, who is at (10, 6); the landing is two further down.
BELOW = (10, 7)
CLOSING = 1915


def at_the_wings(core):
    sess = boot(core)
    go_to(sess, "Wings")
    sess.until("control on the wings",
               lambda: sess.map_() == WINGS and sess.has_control(), 600)
    return sess


def wait_for_a_box(sess, ticks=120):
    for _ in range(ticks):
        if sess.byte("msg_open"):
            return True
        sess.advance()
    return False


def test_with_a_he_talks_and_then_his_second_page(core):
    sess = at_the_wings(core)
    step(sess, "up", 2)
    assert sess.cell() == BELOW
    assert not sess.switch(CLOSING)
    sess.press("a")
    assert wait_for_a_box(sess), (
        "A against the keeper did not trigger his touch page")
    close_the_boxes(sess)
    assert sess.switch(CLOSING), "his touch page did not turn 1915 on"
    sess.press("a")
    assert wait_for_a_box(sess), "with 1915, A did not open his second page"


def test_bumping_into_him_triggers_his_touch_page(core):
    sess = at_the_wings(core)
    sess.run(40, holding=("up",))
    assert sess.cell() == BELOW, "the hero did not reach the cell below him"
    assert wait_for_a_box(sess), (
        "bumping into the keeper did not trigger his touch page")
    close_the_boxes(sess)
    assert sess.switch(CLOSING)
