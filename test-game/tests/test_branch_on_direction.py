"""`ConditionalBranch` by a character's direction, `OP_IF_FACING`.

The case `direction`, from the tester's "Commands", lands the hero on the
workshop, map 24, facing left, and the Director's page asks, each of the
four directions setting a variable when it holds: where the Mover faces
—down, as his page draws him—; the same after a route turns him right;
where the Director faces, who has no graphic and so no row in the table of
characters —down, RM2k's default—; and where the hero faces. A branch that
always answered the same would answer yes to more than one.

It came from A Blurred Line's suite, in the ports, on 2026-11-29, where it
was `test_conditional_by_direction.py` on its map 5.
"""

from workshop import arrived

UP, RIGHT, DOWN, LEFT = range(4)


def test_each_answers_the_one_direction_it_faces(core):
    sess = arrived(core, "direction")
    sess.until("the page over", lambda: sess.switch(1401), 300)

    def said(base):
        return [d for d in range(4) if sess.variable(base + d)]

    assert said(2250) == [DOWN], "the Mover answered %s" % said(2250)
    assert said(2254) == [RIGHT], "the Mover turned right answered %s" % said(2254)
    assert said(2258) == [DOWN], "the Director answered %s" % said(2258)
    assert said(2262) == [LEFT], "the hero answered %s" % said(2262)
