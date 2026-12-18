"""`ChangeFaceGraphic` in a troop's pages: the face a battle's box draws.

RM2k's battle has the map's message window, `Window_Message`, and the face
is the one state of `Game_System`: a battle clears it as it starts, a
troop's page sets it, it stays from a page to the next, and past the battle
on the map's page that started it. The lines of the fight are another
window's and have none. Until 2026-12-18 the command kept its page out. See
`runtime/battle_face.s` and the task
`unterwegs-in-dusterburg-change-face-graphic-in-troop-pages` in
the-advocate-work.

The case `troop-faces` fights the Council, eight enemies of seven drawings
—every battler palette taken, the first of which is the one the face
borrows on the band's lines— over the Arena's backdrop:

* on turn 0, a face on the left, another on the right and mirrored, and a
  box with no command between, which keeps it;
* on turn 1, a box that names none and has the last page's; another face
  over a flash, the same with a tint coming, and a box after the face is
  cleared, with the whole line;
* on turn 2, a fourth face and the battle's end; and on the map, a box with
  that face, and one after it is cleared.
"""

import pytest

from battle import Fight, lines, until_mode, until_the_battle
from play import playing
from rm2k_snes_harness import MESSAGE_SHOWN, engine, golden

BAND = 128


def halves(sess):
    """The scene's pixels and the band's, as bytes."""
    img = sess.image().convert("RGB")
    w, h = img.size
    return (img.crop((0, 0, w, BAND)).tobytes(),
            img.crop((0, BAND, w, h)).tobytes())


def the_council(core, **options):
    """The battle, up, with its first box: turn 0's."""
    sess = playing(core, "troop-faces", **options)
    until_the_battle(sess)
    f = Fight(sess)
    until_the_box(sess, f)
    return sess, f


def message(sess, f):
    if f.mode() != "PAGE":
        return 0xFFFF
    return f.word(sess.symbol("BA_PAGE_MSG"))


def until_the_box(sess, f, before=0xFFFF, limit=600):
    """A page's box other than `before`, and what it takes to show."""
    for _ in range(limit):
        if message(sess, f) not in (0xFFFF, before) and shows(sess, f):
            sess.console.hold()
            sess.console.run(2)
            return
        sess.console.run(1)
    raise AssertionError("the page did not show its next box")


def shows(sess, f):
    """The text layer is done and the face on the screen is the box's."""
    return (f.byte("TL_IDLE_DONE") and not f.byte("TL_MAP_DIRTY")
            and f.far_byte("ba_face_shown") == f.far_byte("ba_face_goal"))


def until_the_scene_is_still(sess, limit=600):
    """The scene the same for half a second: a fade moves it every few
    frames, and over eight enemies not at a frame each."""
    scene, still = halves(sess)[0], 0
    for _ in range(limit):
        sess.console.run(1)
        now = halves(sess)[0]
        still = still + 1 if now == scene else 0
        scene = now
        if still == 30:
            return
    raise AssertionError("the scene does not stop changing")


def next_box(sess, f):
    before = message(sess, f)
    assert before != 0xFFFF, "there is no box to close"
    f.play_frames()
    until_the_box(sess, f, before)


def a_turn(sess, f):
    """Closes the box up, which is the page's last, and defends."""
    f.play_frames()
    until_mode(sess, "COMMAND")
    f.give_command(("defend",))


def test_the_boxes_of_a_battle_with_their_faces(core):
    """A golden each: the left, the right and mirrored with the same one
    kept, a page that names none, and none. The box that keeps the face has
    the page's third text, so it is told by its golden too."""
    sess, f = the_council(core)
    golden("battle-face-left", sess.image(), core)
    next_box(sess, f)
    golden("battle-face-right-mirrored", sess.image(), core)
    next_box(sess, f)
    golden("battle-face-stays", sess.image(), core)
    a_turn(sess, f)
    until_the_box(sess, f)
    golden("battle-face-of-the-last-page", sess.image(), core)
    next_box(sess, f)
    next_box(sess, f)
    until_the_scene_is_still(sess)
    golden("battle-face-tinted", sess.image(), core)
    next_box(sess, f)
    golden("battle-face-cleared", sess.image(), core)


def written(sess):
    """The columns the box's lines start at, and what they say, in one."""
    rows = [r for r in lines(sess, engine.BA_PAGE_MSG_ROW0, 4) if r]
    return {len(r) - len(r.lstrip()) for r in rows}, " ".join(
        " ".join(rows).split())


def test_the_text_starts_past_the_face_and_fits_beside_it(core):
    """Nine cells in with the face on the left, the box's first column with
    it on the right or with none; every line whole."""
    sess, f = the_council(core)
    first = engine.BA_PAGE_MSG_COL
    assert written(sess) == (
        {first + engine.MSG_FACE_TEXT_X // 8},
        "Seven of us speak, with our faces on.")
    next_box(sess, f)
    assert written(sess) == (
        {first}, "On the right, mirrored: the line stops before it, and the "
        "rest goes under.")


def test_the_face_changes_with_the_text(core):
    """From a box to the next, no frame shows one's text with the other's
    face, nor a face with its tiles half up: the band is the first box whole
    or the second whole."""
    sess, f = the_council(core)
    _, before = halves(sess)
    seen = []
    for n in range(60):
        sess.console.hold(*(("a",) if n < 2 else ()))
        sess.console.run(1)
        seen.append(halves(sess)[1])
    after = seen[-1]
    assert after != before
    assert [k for k, band in enumerate(seen) if band not in (before, after)] \
        == []


@pytest.mark.parametrize("msu", (False, True), ids=("rom", "msu"))
def test_the_scene_keeps_its_colours_under_a_face(core, msu):
    """The face's colours go over the first battler's on the band's lines
    only: the scene is the same pixel by pixel with a face, with another and
    with none, and a flash ends where it started."""
    sess, f = the_council(core)
    scene, _ = halves(sess)
    next_box(sess, f)
    assert halves(sess)[0] == scene, "the right one's"
    next_box(sess, f)
    for n in range(60):
        sess.console.hold(*(("a",) if n < 2 else ()))
        sess.console.run(1)
        assert halves(sess)[0] == scene, "%d frames after it went" % n
    f.give_command(("defend",))
    until_the_box(sess, f)
    assert halves(sess)[0] == scene, "turn 1's"
    f.play_frames()
    flashed = False
    for _ in range(400):
        sess.console.run(1)
        flashed = flashed or halves(sess)[0] != scene
        if flashed and not sess.word("flash_level"):
            break
    sess.console.run(4)
    assert flashed, "the flash did not show"
    assert message(sess, f) != 0xFFFF
    assert halves(sess)[0] == scene, "after the flash, the face still up"


def test_a_tint_reaches_the_battler_the_face_borrows_from(core):
    """The tint that comes while a face is up: the scene at its end is the
    same with the face and, a box later, without it."""
    sess, f = the_council(core)
    next_box(sess, f)
    next_box(sess, f)
    a_turn(sess, f)
    until_the_box(sess, f)
    next_box(sess, f)
    until_the_scene_is_still(sess)
    before = halves(sess)[0]
    next_box(sess, f)
    until_the_scene_is_still(sess)
    tinted = halves(sess)[0]
    assert tinted != before, "the tint did not show"
    next_box(sess, f)
    assert halves(sess)[0] == tinted


def test_the_battle_ends_without_the_face_and_the_map_has_it(core):
    """The `TerminateBattle` after the fourth face: the scene's colours go
    out with the battle, the map's are its own again, and its box has the
    face the battle left, until it is cleared."""
    sess, f = the_council(core)
    next_box(sess, f)
    next_box(sess, f)
    a_turn(sess, f)
    until_the_box(sess, f)
    for _ in range(3):
        next_box(sess, f)
    a_turn(sess, f)
    until_the_box(sess, f)
    # With a wait and a colour in the middle, which the battle's box does not
    # do: until 2026-12-18 each was drawn as two letters, and the line ended
    # two short.
    assert written(sess)[1] == "That is all. Go back to your map."
    f.play_frames()
    until_up(sess)
    assert not f.is_open()
    golden("battle-face-on-the-map", sess.image(), core)
    sess.press("a")
    until_up(sess)
    golden("battle-face-cleared-on-the-map", sess.image(), core)
    sess.press("a")
    sess.until("the case over", sess.has_control, 300)


def until_up(sess, limit=1200):
    """The map's box, whole, from frames: the battle has no ticks."""
    for _ in range(limit):
        if (not sess.byte("menu_open") and sess.byte("msg_open")
                and sess.byte("msg_state") == MESSAGE_SHOWN
                and not sess.byte("msg_upload")):
            sess.console.run(60)
            return
        sess.console.run(1)
    raise AssertionError("the map's box did not show")
