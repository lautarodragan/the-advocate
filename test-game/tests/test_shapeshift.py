"""A parallel common event gives the leader another CharSet, and back.

Vampires Dawn's wolf and bat are that: a skill turns a switch on, and its
parallel common event —18, `Wolfsverwandlung Asg`, for Asgar— gives the
hero a CharSet with `ChangeSpriteAssociation`, waits in a `Loop` until its
time runs out or the `Retransform` skill turns switch 31 on, gives the
hero their own back and turns its own switch off. Until 2026-12-07 a
common event's body had no table to number the graphic in —the
associations were gathered only from the maps' pages—, so it did not
compile: the switch went on with nobody to turn it off, and the wolf had
no way back. The task is
`vampires-dawn-transformations-dont-compile`, in the-advocate-work.

Common event 43, `Shapeshift`, on switch 1991, does it with `Object1` 2,
which no page of the game names, and People1 2, the Hero's own; switch
1992 is its `Retransform`. Case `shapeshift`, from the tester's "Hero and
keys", turns 1991 on, waits two seconds and turns 1992 on.
"""

from rm2k_snes_harness import golden

from play import boot, run_case

SHAPESHIFT, RETRANSFORM = 1991, 1992


def hero_cell(sess):
    """The hero's 16x32, at their feet's cell and the one above."""
    x = sess.word("hero_x") - sess.word("camera_x")
    y = sess.word("hero_y") - sess.word("camera_y")
    return sess.image().convert("RGB").crop((x, y - 16, x + 16, y + 16))


def test_a_parallel_common_event_changes_the_hero_and_back(core):
    sess = boot(core, seen=True)
    sess.until("control", sess.has_control, 300)
    own = hero_cell(sess).tobytes()
    run_case(sess, "shapeshift")
    sess.until("the shapeshift's switch", lambda: sess.switch(SHAPESHIFT), 120)
    sess.run(10)
    assert hero_cell(sess).tobytes() != own, (
        "with switch 1991 on the hero is drawn as before: common event 43 "
        "did not run, or its ChangeSpriteAssociation did not compile")
    golden("shapeshift-changed", sess.image(), core)
    sess.until("the shapeshift's end", lambda: not sess.switch(SHAPESHIFT), 300)
    assert not sess.switch(RETRANSFORM), "common event 43 did not turn 1992 off"
    sess.until("control", sess.has_control, 300)
    sess.run(2)
    assert hero_cell(sess).tobytes() == own, (
        "after the shapeshift the hero is not drawn with their own CharSet")
    golden("shapeshift-back", sess.image(), core)
