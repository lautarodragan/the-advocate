"""`ConditionalBranch` 8 on touch and collision pages: whether the decision
key started the page.

RPG_RT keeps it per event: `Game_Event::ScheduleForegroundExecution` notes
`triggered_by_decision_key` every time it is called, `Game_Map::Update`
pushes the waiting event's page as an action frame if it was, and the
branch reads the frame's `triggered_by_decision_key`. The action key passes
`true` for the touch and collision pages in front as well
(`Game_Player::CheckActionEvent`); a bump, a step onto the cell and an
event walking into the hero pass `false`; a called frame is pushed with
none. Action pages always answer yes and automatic and parallel ones no,
which the compiler answers itself; until 2026-12-15 a touch or collision
page that asked did not compile, and Alter Aila left 382 map pages out for
it: see tasks/a-branch-on-the-decision-key-does-not-compile.md in
the-advocate-work.

The keys, map 131. Each page sets its variable to 1 for yes and to 2 for
no:

* Bump, (5, 5), a touch page on the hero's layer: variable 2181. The case
  `keys` lands right below, facing it.
* Called, (14, 2), the same, called by Caller's action page at (9, 5):
  variable 2182. The case `keys-call` lands below Caller.
* Mat, (12, 8), a collision page below the hero: variable 2183. The case
  `keys-mat` lands right below it.

Seen red with the tools before the change: none of the pages compiled, and
every variable stays 0.
"""

from play import playing

BUMP, CALLED, MAT = 2181, 2182, 2183
YES, NO = 1, 2
KEYS = 131


def arrive(core, case, cell):
    sess = playing(core, case)
    sess.until("on the keys with control",
               lambda: sess.map_() == KEYS and sess.has_control(), 600)
    assert sess.cell() == cell, "the hero is at %s" % (sess.cell(),)
    return sess


def settle(sess, ticks=30):
    for _ in range(60):
        if not sess.byte("step_left"):
            break
        sess.advance()
    for _ in range(ticks):
        sess.advance()
    sess.until("control after the page", sess.has_control, 600)


def test_the_key_on_a_touch_page_says_yes(core):
    sess = arrive(core, "keys", (5, 6))
    sess.press("a")
    settle(sess)
    assert sess.variable(BUMP) == YES, (
        "the touch page the key started answered %d, not yes"
        % sess.variable(BUMP))


def test_a_bump_on_a_touch_page_says_no(core):
    sess = arrive(core, "keys", (5, 6))
    for _ in range(8):
        sess.advance("up")
    settle(sess)
    assert sess.cell() == (5, 6), "the hero walked through the bump"
    assert sess.variable(BUMP) == NO, (
        "the touch page a bump started answered %d, not no"
        % sess.variable(BUMP))


def test_a_called_page_says_no(core):
    sess = arrive(core, "keys-call", (9, 6))
    sess.press("a")
    settle(sess)
    assert sess.variable(CALLED) == NO, (
        "the touch page called from a page the key started answered %d, "
        "not no" % sess.variable(CALLED))


def test_stepping_onto_a_collision_page_says_no(core):
    sess = arrive(core, "keys-mat", (12, 9))
    for _ in range(60):
        sess.advance("up")
        if sess.cell() != (12, 9):
            break
    settle(sess)
    assert sess.cell() == (12, 8), "the hero is at %s" % (sess.cell(),)
    assert sess.variable(MAT) == NO, (
        "the collision page a step started answered %d, not no"
        % sess.variable(MAT))
