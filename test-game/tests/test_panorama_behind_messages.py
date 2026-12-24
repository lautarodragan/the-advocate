"""A message over a panorama that is BG2 itself, in mode 3: what is beside
the box is the painting, as RM2k draws it.

On the window's lines BG2 is the window's tilemap, so where the box has
nothing of its own there was nothing at all: black, on the whole band. The
window's cells carry the panorama's own entries there: beside a frame of
the game's pictures in `runtime/message_beside.s`, and beside the letters
of a message without its background in `runtime/message_layer.s`.

**The easel**, map 825, from the guide or the case `easel` of the
`test-vblank` cartridge: the mural's painting behind a strip of grass.

* **The sitter**, in front of where the guide leaves the hero, speaks in
  the booth's frame —see `test_message_frames.py`—, bare, with a face
  beside it, and once more while the painting is swapped for the one with
  its door open: the tiles the cells name are others then.
* **The critic**, two cells to the right, speaks with neither frame nor
  background: a line, and two while the painting is swapped.
* **The bidder**, ten cells to the left, asks which of three with neither: the
  question and its options in one box, the System's bar on the one chosen.

**What is asked**: every pixel out of the frame and of the face the one of
the screen without the box, taken before it opens —or after it closes, once
the painting is another—; beside the critic's letters, the same on the
lines he types on, but for the letters' own cells, which go over black. And
on the probe's cartridge, that the box opens as soon as its four lines are
up, and that the copy ends inside the vblank. And of the bidder's, at rest
and on every frame while the bar moves: that outside the letters' cells and
the bar's line the painting never goes, that no letter blinks, and that the
bar shows on every option while the arrow is held.

Red before 2026-12-23: with the tools before it the band is black from edge
to edge. The bidder's was black until later that day: a choice carried
nothing.

What it does not cover: a panorama that scrolls on its own or stands
between two cells, which stays black; the seven columns at most at a side
of a frame that does not start on a cell; and a painting swapped under a
message without its background, whose lines go back to black until the next
box: only that no cell shows another picture's tile.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, Session, golden

from arrival import guided
from play import walk_and_talk

EASEL = 825
PROBE = "test-vblank"
BLACK = (0, 0, 0)
# The window's first line at the bottom of the screen, and where the booth's
# frame lies in it: its left edge, its first line and the one past its last.
WINDOW = 144
FRAME = (64, 162, 256, 221)
# The face's cells, on the left: 48x48 from the window's third row.
FACE = (16, 160, 64, 208)
CELL = 8
LINES_OF_A_BOX = 4          # a line a vblank, before the window opens
VBLANK_LAST = 261
MARGIN = 3                  # `VBLANK_WRITES_END`'s, in runtime/far_ram.s


def shown(sess, limit=600):
    sess.until("a box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), limit)
    sess.run(30)


def on_the_probe(core):
    sess = Session(core, case="easel", on=PROBE)
    sess.until("in front of the sitter", lambda: sess.map_() == EASEL
               and sess.has_control() and not sess.byte("fade"), 900)
    sess.run(20)
    return sess


def in_front_of_the_critic(sess):
    while sess.cell()[0] < 16:
        sess.advance("right")
    sess.run(20)
    sess.advance("up")
    sess.run(20)


def differ(one, other):
    """The pixels where the two screens differ."""
    one, other = one.convert("RGB"), other.convert("RGB")
    a, b = one.load(), other.load()
    return [(x, y) for y in range(one.height) for x in range(one.width)
            if a[x, y] != b[x, y]]


def above_the_arrow(pixels):
    """Without the window's bottom row, where the arrow blinks."""
    return [(x, y) for x, y in pixels if y < WINDOW + 9 * CELL]


def outside(pixels, *boxes):
    return [(x, y) for x, y in pixels
            if not any(l <= x < r and t <= y < b for l, t, r, b in boxes)]


def beside_the_frame(core, sess, goldens=False):
    assert sess.byte("PANO_ON") == 3, "the easel's painting is not BG2"
    closed = sess.image()
    walk_and_talk(sess, "up")
    boxes = []
    for name in ("frame", "face", "swapped"):
        shown(sess)
        if name == "swapped":
            sess.until("the door open", lambda: sess.byte("PANO_IMG") == 1, 300)
            sess.run(60)
            assert sess.byte("msg_open"), "the painting closed the box"
        boxes.append(sess.image())
        if goldens:
            golden("easel-" + name, boxes[-1], core)
        sess.press("a")
    sess.until("the sitter is done", sess.has_control, 600)
    sess.run(20)
    # A face starts two lines over the frame, and on those the window is on
    # along the frame too, with nothing to show there.
    over = (FRAME[0], FACE[1], FRAME[2], FRAME[1])
    for name, box, without, own in (
            ("the frame", boxes[0], closed, (FRAME,)),
            ("the frame and the face", boxes[1], closed, (FRAME, FACE, over)),
            ("the frame, once swapped", boxes[2], sess.image(), (FRAME,))):
        lost = outside(differ(box, without), *own)
        assert not lost, (
            "%d pixels beside %s are not the painting's, the first at %s"
            % (len(lost), name, lost[0]))


def test_the_painting_beside_a_frame(core):
    sess = guided(core, "Easel", EASEL)
    sess.run(20)
    beside_the_frame(core, sess, goldens=True)


def test_the_copy_costs_the_box_nothing(core):
    """On the probe's cartridge: the box opens the frame after its fourth
    line is up, and every write ends inside the vblank."""
    sess = on_the_probe(core)
    ends, late, waits = [], [], []
    run = sess.console.run
    since = [0]

    def probed(frames=1, draw=True):
        for _ in range(frames):
            sess.put_word("VBLANK_WRITES_LINE", 0)
            run(1, draw=draw)
            ends.append(sess.word("VBLANK_WRITES_LINE"))
            late.append(sess.byte("BESIDE_LATE"))
            # Its lines are all up and the window is not.
            if (sess.byte("msg_state") == 2 and not sess.byte("msg_open")
                    and not sess.byte("msg_upload")):
                since[0] += 1
            else:
                waits.append(since[0])
                since[0] = 0

    sess.console.run = probed
    beside_the_frame(core, sess)
    assert any(ends), "no frame wrote anything: is the probe on?"
    assert max(ends) <= VBLANK_LAST - MARGIN, (
        "a write ended on line %d" % max(ends))
    assert not max(late), "a box waited %d vblanks for the painting" % max(late)
    assert max(waits) <= 1, "a box was ready %d frames before" % max(waits)


def test_the_painting_beside_the_letters(core):
    sess = on_the_probe(core)
    in_front_of_the_critic(sess)
    closed = sess.image()
    walk_and_talk(sess, "up")
    for lines in (1, 2):
        shown(sess)
        box = sess.image()
        golden("easel-bare-%d" % lines, box, core)
        if lines == 2:
            sess.until("the door open", lambda: sess.byte("PANO_IMG") == 1, 300)
            sess.run(60)
            assert sess.byte("msg_open"), "the painting closed the box"
            swapped = sess.image().convert("RGB")
        first = WINDOW + CELL
        changed = above_the_arrow(differ(box, closed))
        assert min(y for x, y in changed) >= first
        assert max(y for x, y in changed) < first + 16 * lines
        # A cell is the letters' whole or not at all: where it is not, the
        # painting. "Nothing around it." does not reach half the screen.
        right = max(x for x, y in changed)
        assert right < box.width // 2, (
            "the painting is lost as far as column %d" % right)
        sess.press("a")
    sess.until("the critic is done", sess.has_control, 600)
    sess.run(20)
    # Swapped under the letters, no cell shows the new picture's tiles in the
    # old one's places: its lines are the painting's, the letters' or black.
    after = sess.image()
    ink = {box.convert("RGB").getpixel(at) for at in changed}
    assert len(ink) <= 8, "more than the text's colours and black: %s" % ink
    odd = [at for at in above_the_arrow(differ(swapped, after))
           if swapped.getpixel(at) not in ink | {BLACK}]
    assert not odd, "%d pixels of another picture, the first at %s" % (
        len(odd), odd[0])


LINE = 16


def lost_on(box, closed, line):
    """The columns of a line of text that are not the painting's."""
    top = WINDOW + CELL + LINE * line
    return {x for x, y in differ(box, closed) if top <= y < top + LINE}


def barred(box, closed):
    """The lines the bar is on, whole: two for a moment when it goes up."""
    return {line for line in range(4)
            if len(lost_on(box, closed, line)) > 200}


def test_the_painting_beside_a_choice(core):
    """Where the bar is, the whole line is the System's; everywhere else the
    painting goes on past the letters, also while the bar moves. And with
    the arrow held, the bar shows on every option it goes over."""
    sess = on_the_probe(core)
    while sess.cell()[0] > 4:
        sess.advance("left")
    sess.run(20)
    sess.advance("up")
    sess.run(20)
    closed = sess.image()
    walk_and_talk(sess, "up")

    def asked():
        sess.until("the choice", lambda:
                   sess.byte("pick_active") == sess.symbol("PICK_CHOICE")
                   and not sess.byte("msg_state")
                   and not sess.byte("msg_upload"), 600)
        sess.run(8)
        return sess.image()

    def held(box, bar):
        assert barred(box, closed) == {bar}
        for line in {0, 1, 2, 3} - {bar}:
            lost = lost_on(box, closed, line)
            assert lost and max(lost) < 200, (
                "the painting is lost on line %d on columns %s"
                % (line, sorted(lost)))

    def frames(count, button=None):
        """What each of the next frames shows, with the button down on the
        first two, or on all of them."""
        shown, late = [], []
        for n in range(count):
            sess.console.hold(*([button] if button and n < 2 else []))
            sess.put_word("VBLANK_WRITES_LINE", 0)
            sess.console.run(1)
            late.append(sess.word("VBLANK_WRITES_LINE"))
            shown.append(sess.image())
        assert max(late) <= VBLANK_LAST - MARGIN, (
            "a write ended on line %d" % max(late))
        return shown

    rest = asked()
    held(rest, 1)
    golden("easel-choice", rest, core)

    def crop(image, line):
        top = WINDOW + CELL + LINE * line
        return image.convert("RGB").crop(
            (0, top, image.width, top + LINE)).tobytes()

    for bar in (2, 3, 1):
        moving = frames(16, "down")
        now = asked()
        held(now, bar)
        # Each line of each frame is the one from before or the one from
        # after, and it takes the two lines three frames each at the most.
        for n, frame in enumerate(moving):
            for line in range(4):
                assert crop(frame, line) in (crop(rest, line), crop(now, line)), (
                    "frame %d shows line %d half drawn" % (n, line))
        first = [n for n, f in enumerate(moving) if barred(f, closed) == {bar}]
        assert first and first[0] <= 7, "the bar took %s frames" % first[:1]
        rest = now

    sess.console.hold("down")
    seen = set()
    for _ in range(80):
        sess.console.run(1)
        now = barred(sess.image(), closed)
        if len(now) == 1:
            seen |= now
    sess.console.hold()
    assert seen == {1, 2, 3}, (
        "with the arrow held the bar only shows on %s" % seen)
    asked()
    sess.press("a")
    sess.until("the bidder is done", sess.has_control, 600)
    sess.run(20)
    assert not differ(sess.image(), closed), "the choice left something"
