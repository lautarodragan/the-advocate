"""A battle animation on the map, `OP_ANIMATION`: its flashes and its
drawing, on the hero and on an event.

Two animations of the database, both drawn with EasyRPG's `Battle/Blow`:

    2, Flare   of screen scope, 28 frames: a cell that sweeps the screen,
               a white flash of the whole screen on frame 2 and red ones
               on frames 21, 23 and 26 —odd and even—, which is what is
               looked at: the console shrinks its drawing to fit the box
    3, Blow    on its target, 24 frames: a cell falling onto it, frames
               7 to 9 empty, and a cell growing from half its size

The cases, from the tester's "Commands", go to the workshop, map 24, where
its Director's page shows them, waited for: `animation` the Flare and
`animation-drawing` the Blow on the hero, `animation-event` the Blow on the
Mover —another path: the hero's place comes from `hero_x`, an event's from
its row—. An empty frame draws nothing: the screen is the map there.

They came from A Blurred Line's suite, in the ports, on 2026-11-29, where
they were the same three with its animations 82 and 78 on its map 6;
`animation` found there that a screen flash with odd frames started on the
phase no page takes.

`animation-global-walk` is the `global` Blow, not waited for, while a route
walks the hero six cells left: the grid is the map's, so with the camera
moving the Blows stay on their cells and slide over the screen with them.

`animation-box` is the Blow waited for and then again with a box opening
over it: a vblank the window takes for a line does not take the Blow's row
too, so the row waits for the next. See
`test_a_row_waits_for_the_window_s_line`.

And `animation-menu`, from the same suite on 2026-11-30: the Director shows
the Blow on the hero waited, waits a second, and shows it again without
waiting, so its page ends with the second one on its first frame and the
player opens the pause menu over it. What it looks at is the box in VRAM,
not the screen: see `test_the_box_comes_back_whole_from_the_menu`.
"""

import pytest

from rm2k_snes_harness import BSNES, golden

from arrival import arrived as arrived_at
from workshop import arrived, same, ticks, until_tick

# The ticks looked at, counted from the arrival.
TICKS = {
    "animation": (4, 15, 29, 45),
    "animation-drawing": (1, 29, 41, 47),
    "animation-event": (11, 29, 41),
    # On the Spot, an event with no graphic two cells right of the hero and
    # two up: RM2k draws it there as on any other.
    "animation-spot": (1, 29),
    # And `global`: the Blow at each point of a 320x160 grid fixed to the
    # map, the ones the screen reaches.
    "animation-global": (1, 29),
    # And with the camera moving under it: the hero starts walking with the
    # Blow, and every look is mid-walk but the last, on its sixth cell.
    "animation-global-walk": (5, 21, 33, 45),
    # The Flare, of `screen` scope, shown `global`: its cell sweeps past the
    # edge a screen centred on it has, and it is whole there, since that is
    # the middle of the screen from the next point of the grid.
    "animation-global-screen": (9, 21, 35, 47),
}
# A tick on the Blow's empty frames, after its screen flash.
EMPTY = 13


@pytest.mark.parametrize("case", sorted(TICKS))
def test_the_animation_s_frames(core, case):
    sess = arrived(core, case)
    for tick in TICKS[case]:
        until_tick(sess, tick)
        golden("%s-%d" % (case, tick), sess.image(), core)
    sess.until("the page over", sess.has_control, 300)


def test_a_flash_does_not_show_under_an_animation(core):
    """`animation-over-flash`: a red `FlashScreen` of a second, asked for
    twelve ticks into the Blow, once its own flash is over. RM2k sets the
    screen's flash on every update of an animation, to what its timeline has
    or to none, so no red is seen: every tick is the one of the same Blow
    without it. Nor does the red come back when the Blow ends, with half of
    its second to go."""
    plain, flashed = (ticks(arrived(core, case), 54)
                      for case in ("animation-drawing", "animation-over-flash"))
    other = [t + 1 for t, two in enumerate(zip(plain, flashed))
             if not same(*two)]
    assert not other, (
        "ticks %s of the Blow are others with a FlashScreen before it" % other)


@pytest.mark.parametrize("case", ("animation", "animation-drawing",
                                  "animation-global-walk"))
def test_no_drawing_is_shown_in_part(core, case):
    """The Flare's drawings and the Blow's, of one row of blocks and of two,
    one after the other: on every tick what is shown is a drawing whole, the
    one before until the last row of the new one goes up, and then the new
    one.

    Each row of a map's shows a row of a drawing —`ANIMR_PTR`, whose fourth
    byte is 1 for the drawing the frame asks for and 0 for the one before—.
    The workshop has three, so a drawing of two goes up around the one shown
    with one over it at most. The Flare is listed as whole and has some of
    three, which go over two or three rows of the one shown: there the rows
    change one at a time, and there are never fewer than it had. Until 2026-12-24 it had two, the layout it got
    first, and a drawing of two rows after one of a single row was on the
    screen without its second for as long as that took to go up: A Blurred
    Line's crash, map 49, showed half its fire."""
    sess = arrived(core, case)
    room = sess.byte("ANIMR_ROOM")
    assert room > 2, (
        "the workshop has %d row(s) for its animations: two drawings of two "
        "do not change whole there" % room)
    rows, parts = set(), []
    for tick in range(300):
        if not sess.byte("ANIMB_ACTIVE"):
            break
        table = sess.console.ram(sess._ram("ANIMR_PTR"), 4 * room)
        place = [table[4 * k + 3] for k in range(room) if table[4 * k + 2]]
        new, old = place.count(1), place.count(0)
        its, before = sess.byte("ANIMR_ROWS"), sess.byte("ANIMR_SHOWN")
        whole = (its, 0) if new else (0, before)
        # Before the last row goes up, `ANIMR_SHOWN` is the old one's.
        over = before + its - room if new < its else 0
        if (new, old) != whole and (over < 2 or new + old < before):
            parts.append((tick, sess.word("ANIMB_FRAME"), new, old, whole))
        rows.add(new)
        sess.advance()
    assert 2 in rows, (
        "the drawings here have %s rows: the case shows nothing in parts"
        % sorted(rows))
    assert not parts, (
        "(tick, frame, rows of the new drawing shown, rows of the old one, "
        "what a whole one is): %s" % parts)


@pytest.mark.parametrize("case", ("animation-drawing", "animation-event"))
def test_an_empty_frame_draws_nothing(core, case):
    sess = arrived(core, case)
    before = sess.image()
    until_tick(sess, EMPTY)
    assert same(sess.image(), before), (
        "on the Blow's empty frames something is drawn over the map")


# A row of blocks of the animation: up to 2 KB of tiles in VRAM, rebuilt in
# far RAM —`ANIMB_BUF`— and uploaded on the vblank after `ANIMB_UPLOAD`.
BOX_BYTES = 2048


def _box(sess):
    """What is in the row of the animation sent last, up to the last tile its
    objects read: the ones after it are not sent. bsnes
    does not expose VRAM through libretro, so there `ANIMB_BUF` is looked at,
    which is where vblank copies it from."""
    sent = sess.word("ANIMR_LEN")
    assert 0 < sent <= BOX_BYTES
    if sess.core == BSNES:
        return sess.console.ram(sess.symbol("ANIMB_BUF") & 0x1FFFF, sent)
    # The row sent last: a drawing goes in the rows the one before it left.
    row = sess.symbol("ANIMR_VRAM") + 2 * sess.byte("ANIMR_SEND")
    at = int.from_bytes(sess.console.ram(row & 0x1FFFF, 2), "little")
    words = sess.console.vram(at, sent // 2)
    return b"".join(w.to_bytes(2, "little") for w in words)


def _frames(sess, limit):
    """Ticks until the animation is over: {frame: what the box holds once
    it is uploaded}, the first time each frame is seen."""
    seen = {}
    for _ in range(limit):
        sess.advance()
        if not sess.byte("ANIMB_ACTIVE"):
            return seen
        # Just chosen and not uploaded yet: the row holds the previous one.
        # And no frame yet, right after the menu: its next tick looks at it.
        if (not sess.byte("ANIMB_UPLOAD")
                and sess.byte("ANIMR_NEXT") >= sess.byte("ANIMR_ROWS")
                and sess.word("ANIMB_FRAME") != 0xFFFF):
            seen.setdefault(sess.word("ANIMB_FRAME"), _box(sess))
    raise AssertionError("%d ticks and the animation is still on" % limit)


def test_the_box_comes_back_whole_from_the_menu(core):
    """With an animation half drawn, opening and closing the pause menu does
    not leave stray tiles in the box: each frame after the menu is the same
    as the ROM drew it before, the first time the Blow played, in the same
    session.

    Since 2026-10-01 each frame is decompressed to `LZ2_BUFFER` and the
    previous one is erased by reading its tiles from there; coming back from
    the menu —or from the shop, the slots or a battle— goes through
    `back_to_map`, which uploads the map's tiles again through that same
    buffer. Without `anim_buf_clear` at the end of `back_to_map`, the previous
    frame was erased by reading background tiles as if they were box numbers:
    old tiles were left and it wrote beyond `ANIMB_BUF`.

    It came from A Blurred Line's suite, where its case was a test page
    that drew its animation 78 on its map 6 and the test wrote the ROM's
    row to start it again; here the page plays it twice, as a game would.
    """
    sess = arrived(core, "animation-menu")
    sess.until("the Blow on", lambda: sess.byte("ANIMB_ACTIVE"), 30)
    frames = sess.word("ANIMB_N")
    # The waited one; the page's second of wait after it lets its drawing
    # end before the second one starts.
    wanted = _frames(sess, 4 * frames)
    # Not every one: a frame after a drawing of three rows of blocks starts
    # a tick late and is whole for one tick, between two looks.
    assert len(wanted) > frames * 3 // 4 and 0 in wanted, (
        "the Blow has %d frames and the box showed %s"
        % (frames, sorted(wanted)))
    # The second one, without waiting: the page is over a tick after it
    # starts, and the hero is free with the Blow on its first frames.
    sess.until("the second Blow", lambda: sess.byte("ANIMB_ACTIVE"), 120)
    sess.until("the page over", sess.has_control, 30)
    assert sess.byte("ANIMB_ACTIVE"), "the second Blow is not on"
    started = sess.word("ANIMB_FRAME")
    assert started < frames // 2, (
        "the hero was free only on frame %d of the second Blow" % started)
    clock = sess.word("ANIMB_T")
    sess.choose("b")
    sess.screen_up()
    sess.console.run(30)
    # One tick at most: the one the press is read on, before the menu opens.
    assert sess.word("ANIMB_T") <= clock + 1, (
        "the Blow went on under the menu, as the map does not")
    # Closed with a bare press, frame by frame: `choose` would let the map
    # run half a second before the first frame is looked at.
    sess.console.hold("b")
    sess.console.run(2)
    sess.console.hold()
    for _ in range(120):
        if not sess.byte("menu_open"):
            break
        sess.console.run(1)
    else:
        raise AssertionError("B did not close the pause menu")
    resumed = started
    after = _frames(sess, 4 * frames)
    assert set(wanted) & set(range(resumed + 2, frames)) <= set(after), (
        "after the menu the Blow showed frames %s, from %d"
        % (sorted(after), resumed))
    wrong = [k for k in after if k in wanted and after[k] != wanted[k]]
    assert not wrong, (
        "after the menu, the Blow showed frames %s different from the ones "
        "it drew before it" % sorted(set(wrong)))


def test_a_row_waits_for_the_window_s_line(core):
    """A box that opens while an animation draws does not lose it a drawing:
    the vblank that uploads a line of the box is not given the Blow's row
    as well —`anim_drawing_oam` leaves `ANIMR_GO` at zero while `msg_upload`
    is on—, so the row built waits, with its objects still the old
    drawing's, and goes up on the first vblank the window leaves. What each
    frame then holds is what the Blow drew with no box, the first time it
    played, in the same session.

    With the row on top of a line the vblank ran ten lines past its end and
    the window's HDMA was turned on mid-frame: Zounds' map 89, 2026-10-19.
    """
    sess = arrived(core, "animation-box")
    sess.until("the Blow on", lambda: sess.byte("ANIMB_ACTIVE"), 30)
    frames = sess.word("ANIMB_N")
    wanted = _frames(sess, 4 * frames)
    assert len(wanted) > frames * 3 // 4 and 0 in wanted, (
        "the Blow has %d frames and the box showed %s"
        % (frames, sorted(wanted)))
    sess.until("the second Blow", lambda: sess.byte("ANIMB_ACTIVE"), 120)
    seen, waited, together = {}, 0, 0
    for _ in range(4 * frames):
        sess.advance()
        if not sess.byte("ANIMB_ACTIVE"):
            break
        if sess.byte("ANIMB_UPLOAD") and sess.byte("msg_upload"):
            if sess.byte("ANIMR_GO"):
                together += 1
            else:
                waited += 1
        if (not sess.byte("ANIMB_UPLOAD")
                and sess.byte("ANIMR_NEXT") >= sess.byte("ANIMR_ROWS")
                and sess.word("ANIMB_FRAME") != 0xFFFF):
            seen.setdefault(sess.word("ANIMB_FRAME"), _box(sess))
    else:
        raise AssertionError("the second Blow is still on")
    assert waited, (
        "no row of the Blow was built on a tick the box uploaded a line: "
        "the case does not reach what it is for")
    assert not together, (
        "on %d ticks the Blow's row went up in the vblank of a line of the "
        "box" % together)
    assert len(seen) > frames // 2, (
        "under the box the Blow showed only frames %s" % sorted(seen))
    wrong = [k for k in seen if k in wanted and seen[k] != wanted[k]]
    assert not wrong, (
        "under the box, the Blow showed frames %s different from the ones "
        "it drew before it" % sorted(wrong))
    sess.until("the box up", sess.box_up, 120, seen=True)
    golden("animation-box", sess.image(), core)


def test_a_row_waits_for_the_box_s_tables(core):
    """`animation-typed`: a short box typed whole while the Blow draws. The
    vblank after its last letter, `msg_state` at 2, builds the window's HDMA
    tables again and has no line of it to upload, so `msg_upload` does not
    say it: a row on top ran it past its end, and the HDMA waited for the
    next one. On A Blurred Line's map 311, 2026-12-23, the shadow a picture
    draws was not there for that frame."""
    sess = arrived(core, "animation-typed")
    sess.until("the Blow on", lambda: sess.byte("ANIMB_ACTIVE"), 30)
    waited = together = 0
    for _ in range(4 * sess.word("ANIMB_N")):
        sess.advance()
        if not sess.byte("ANIMB_ACTIVE"):
            break
        if (sess.byte("ANIMB_UPLOAD") and sess.byte("msg_state") == 2
                and not sess.byte("msg_upload")):
            if sess.byte("ANIMR_GO"):
                together += 1
            else:
                waited += 1
    assert waited or together, (
        "no row of the Blow was built on the tick the box was done: the case "
        "does not reach what it is for")
    assert not together, (
        "the Blow's row went up in the vblank of the window's tables")


# The Flare, animation 2: four rows of blocks at its size, which the
# workshop's two rows shrink.
MONITOR, DEPOT = 86, 61
# Console frames from the Flare's first: a drawing of three rows whole, the
# next of three, and the one of four.
FLARE_TICKS = (17, 31, 48)


def _flare(core, case, where):
    """The case's Flare started on map `where`: the session on its first
    frame, and what the map has for it."""
    sess = arrived_at(core, case, where)
    sess.until("the Flare on", lambda: sess.byte("ANIMB_ACTIVE"), 200,
               seen=True)
    return sess


def _flare_goldens(sess, case, core):
    """The goldens of `FLARE_TICKS`, and the most rows a drawing had."""
    most = 0
    for tick in range(1, FLARE_TICKS[-1] + 1):
        sess.advance()
        most = max(most, sess.byte("ANIMR_ROWS"))
        if tick in FLARE_TICKS:
            golden("%s-%d" % (case, tick), sess.image(), core)
    return most


def test_a_drawing_of_four_rows_on_a_map_with_four(core):
    """`animation-big`: the Flare on the monitor, whose sprite tiles leave
    it four rows of blocks, so it is at its size, with drawings of three
    rows and of four: more rows than a frame has vblanks, on a map with
    more than two. Each goes up a row a vblank over the one before, since
    the map has no rows for both, and is whole on the goldens' ticks."""
    sess = _flare(core, "animation-big", MONITOR)
    assert sess.byte("ANIMR_ROOM") > 2, (
        "the monitor has %d row(s) for its animations: the case no longer "
        "reaches what it is for" % sess.byte("ANIMR_ROOM"))
    most = _flare_goldens(sess, "animation-big", core)
    assert most > 2, (
        "the Flare's biggest drawing had %d row(s) here" % most)


def test_rows_in_the_sprites_second_name_table(core):
    """`animation-second-table`: the Flare on the depot, whose layout has
    256 sprite tiles —the whole first name table is its bank— and a ground
    that leaves most of its piece free. The second name table goes over
    that: `OBSEL`'s name select says where, and the rows of blocks from the
    fourth on are there. Without them the depot has one row."""
    sess = _flare(core, "animation-second-table", DEPOT)
    assert sess.byte("ANIMR_ELSE"), (
        "none of the depot's rows is outside its sprite tiles")
    assert sess.byte("ANIMR_ROOM") > 2, (
        "the depot has %d row(s) for its animations"
        % sess.byte("ANIMR_ROOM"))
    most = _flare_goldens(sess, "animation-second-table", core)
    assert most > 2, (
        "the Flare's biggest drawing had %d row(s) here" % most)
