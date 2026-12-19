"""What a route gave a character is still there after a battle.

A battle takes the sprites' part of VRAM, and back on the map every row's
pose is uploaded again: see `npc_poses_forget`. Until 2026-12-19 that set
each row up from its page again, so one a route had dressed —command 34—
came back in its page's clothes, and one it had undressed came back at all.
RM2k sets a page up only when it changes.

The costumes, map 501. The Pest, in front of the hero, is a battle with a
wisp of 1 HP. The Fitter, on his right, sends a route to each one:

* *Disguised* gets another drawing, and turns left.
* *Vanished* gets none, and is not seen.
* *Turned* keeps its own and turns left.
* *Dressed* has a page that draws nothing; it gets a drawing and turns left.

*Changed* gets nothing. The Call, on his left, sends a route to the eighteen
ushers, who turn their backs: twelve at once, as many as route slots there
are, so the four above give theirs up, and then six more, who take them from
six ushers. That leaves more without one than the upload queue takes in a
frame. The Bell, behind him, turns 2771 over, which gives
everyone another page: RM2k's `SetupFromPage` undoes the routes' drawings
then, and only then.

The Pest looks away, and turns to whoever talks to it, until its page ends:
through the battle too. It has a route from the Fitter, so it is one more
that a route moves.

The arena, map 37, has who stands still with a single page: the Sentry, who
turns to the hero, fights and goes on talking. Until that day it had somebody
else's drawing from the battle on, what the bank has in the slot for turning.

Each is looked at on the screen, the pixels around its cell.
"""

from battle import Fight, talk, to_the_arena, until_the_battle
from play import boot, go_to
from test_stepping_by_the_page import DOWN, UP, drawing, pose, rows, slots

COSTUMES = 501
DISGUISED, VANISHED, TURNED, DRESSED, CHANGED = PEOPLE = range(5)
USHERS = range(5, 23)
PEST = 23
CHANGES = 2771
# The arena's Sentry: its column in the fighters' row, and its event.
SENTRY_X, SENTRY = 18, 2


def arrive(core):
    sess = boot(core)
    go_to(sess, "Costumes")
    sess.until("control", lambda: sess.map_() == COSTUMES and sess.has_control(), 600)
    sess.run(8)
    return sess


def looks(sess):
    sess.run(1)
    image = sess.image().convert("RGB")
    return {k: drawing(sess, image, k) for k in (*PEOPLE, *USHERS)}


def press(sess, side, done):
    """A on what stands at `side`, until `done`, and until its page ends."""
    sess.run(4, holding=(side,))
    for _ in range(6):
        sess.press("a")
        if done():
            break
    else:
        raise AssertionError("A to the %s did nothing" % side)
    sess.until("control", sess.has_control, 600)
    sess.run(60)


def fit(sess):
    press(sess, "right", lambda: {DISGUISED, VANISHED, TURNED, DRESSED, PEST} <= slots(sess))


def call(sess):
    press(sess, "left", sess.running_a_page)
    assert not slots(sess) & {*PEOPLE, PEST}, (
        "the ushers left someone their route slot: %s" % slots(sess))


def ring(sess):
    before = sess.switch(CHANGES)
    press(sess, "down", lambda: sess.switch(CHANGES) != before)


def win(sess):
    until_the_battle(sess)
    fight = Fight(sess)
    fight.wait("COMMAND")
    fight.play_out()
    fight.close()


def battle(sess):
    sess.run(4, holding=("up",))
    for _ in range(6):
        sess.console.hold("a")
        sess.console.run(4)
        sess.console.hold()
        sess.console.run(8)
        if sess.running_a_page() or sess.byte("menu_open"):
            break
    # Its page waits a little before the battle, and after it.
    turned = pose(sess, PEST)
    assert turned[0] == DOWN, "the Pest did not turn to the hero"
    win(sess)
    sess.run(8)
    assert sess.running_a_page() and pose(sess, PEST) == turned, (
        "the battle undid the Pest's turn: it faces %s" % (pose(sess, PEST),))
    sess.until("control", sess.has_control, 600)
    sess.run(8)
    assert pose(sess, PEST)[0] == UP, "its page ended and it still looks at the hero"


def changed(before, after):
    return {k for k in before if before[k] != after[k]}


def test_who_has_a_route_slot(core):
    sess = arrive(core)
    plain = looks(sess)
    fit(sess)
    fitted = looks(sess)
    assert changed(plain, fitted) == {DISGUISED, VANISHED, TURNED, DRESSED}
    battle(sess)
    assert not changed(fitted, looks(sess)), "the battle undid what the route did"


def test_who_gave_its_route_slot_up(core):
    sess = arrive(core)
    fit(sess)
    fitted = looks(sess)
    call(sess)
    called = looks(sess)
    assert changed(fitted, called) == set(USHERS), "giving the slot up undid the route"
    without = {*PEOPLE, *USHERS} - slots(sess) - {VANISHED, CHANGED}
    assert len(without) > sess.symbol("VQ_MAX"), "they fit in the queue: %s" % without
    battle(sess)
    assert not changed(called, looks(sess)), "the battle undid what the route did"


def test_a_new_page_undoes_it_and_a_battle_does_not_bring_it_back(core):
    sess = arrive(core)
    ring(sess)
    second = looks(sess)
    ring(sess)
    fit(sess)
    ring(sess)
    paged = looks(sess)
    # The two whose page draws the same pose keep facing where the route left
    # them, as RM2k's do: only their drawing is the new page's.
    assert not changed(second, paged) & {VANISHED, CHANGED}
    battle(sess)
    assert not changed(paged, looks(sess)), "the battle changed who a page had dressed"


def test_who_turned_to_the_hero_goes_on_turned_after_the_battle(core):
    sess = boot(core)
    to_the_arena(sess)

    def look():
        sess.until("a box", sess.box_up, 300)
        sess.run(2)
        # No window over the fighters' row.
        return (drawing(sess, sess.image().convert("RGB"), SENTRY),
                {event: row[12] for event, row in rows(sess).items()})

    talk(sess, SENTRY_X)
    drawn, poses = look()
    win(sess)
    after, poses_after = look()
    assert after == drawn, "back from the battle the Sentry is drawn as somebody else"
    # Who turns next starts from its pose: without it, on one foot.
    assert poses_after == poses, "the battle left the rows without their poses"
