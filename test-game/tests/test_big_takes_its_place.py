"""A big picture that takes the place of another: the cases
`big-takes-its-place`, `big-takes-its-place-talking` and
`big-takes-its-place-after-a-screen`, on the meadow.

A picture of the whole screen does not go up in a vblank, so the console
turns the screen off for it: `big_load` in the runtime's `big_picture.s`.
In RPG_RT one takes the place of another with nothing in between, and the
closest the console gets is one black frame. Ib's storybook, 76 of them one
after another, was black for two to four at each change: see
`tasks/a-big-picture-that-replaces-another-blinks.md` in the tasks
repository.

* The first shows `Chart` —some 700 tiles— as picture 1, and three times
  more in its place, sixteen lines higher and back. What is counted is the
  frames each change is black.
* The second does it from a parallel common event, with a box open over it.
  What the window has on its lines is the same after a change: the picture
  that takes the place leaves the window's tilemap alone, which the one up
  put in place.
* The third opens the slot screen over the chart, which loads the map's
  VRAM again when it closes, and then shows it in its other place with a
  box: that one has to put the window's tilemap back in place, though a
  picture is up. Its golden is the same before the change, when every
  picture put it back.

Seen red with the tools before the change: the first one's changes were
black for more than a frame. The third one was green, and is red if
`BIG_SET` is not cleared when the map is loaded again.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, golden

from play import playing

# The most frames of black a change of picture has, on either core.
BLACK = 1
# The lines of the console's screen the box takes, at the top, but for the
# last ones, where its arrow blinks.
BOX = 72


def dark(image):
    return not any(high for _, high in image.getextrema())


def up(sess):
    return sess.byte("BIG_FLAGS") & sess.symbol("BIG_ON")


def changes(sess, limit, over):
    """Frame by frame until `over()`: how many black frames each change of
    big picture had, and the last screen seen before and after each."""
    black, lit, count, seen, at = [], None, 0, [], sess.word("BIG_IMG")
    for _ in range(limit):
        if over():
            return black, seen
        sess.console.run(1)
        image = sess.image()
        if dark(image):
            count += 1
            continue
        if sess.word("BIG_IMG") != at and count:
            black.append(count)
            seen.append((lit, image))
            at = sess.word("BIG_IMG")
        count, lit = 0, image
    raise AssertionError("%d frames and the pictures go on" % limit)


def typed(sess):
    sess.until("the box typed",
               lambda: (sess.byte("msg_open")
                        and sess.byte("msg_state") == MESSAGE_SHOWN
                        and not sess.byte("msg_upload")), 600, seen=True)
    for _ in range(30):
        sess.advance()


def box(image):
    return image.convert("RGB").crop((0, 0, image.size[0], BOX))


def test_a_change_is_one_black_frame(core):
    sess = playing(core, "big-takes-its-place", seen=True)
    sess.until("the first chart", lambda: up(sess), 300, seen=True)
    sess.run(10)
    black, _ = changes(sess, 600, lambda: not up(sess))
    assert len(black) == 3, "%d changes of picture, not three" % len(black)
    assert max(black) <= BLACK, "black frames in each change: %s" % black


def test_the_box_over_it_stays(core):
    sess = playing(core, "big-takes-its-place-talking", seen=True)
    typed(sess)
    assert up(sess)
    end = sess.tick + 200
    count = 0
    before = box(sess.image())

    def over():
        nonlocal count
        count += 1
        return count > 300

    black, seen = changes(sess, 400, over)
    assert sess.tick <= end and len(seen) >= 3, "the picture did not change"
    for old, new in seen:
        assert old.tobytes() != new.tobytes(), "the chart did not move"
        assert box(old).tobytes() == before.tobytes()
        assert box(new).tobytes() == before.tobytes(), (
            "the box is not whole after the chart moved under it")
    assert max(black) <= BLACK, "black frames in each change: %s" % black
    sess.press("a")
    sess.until("the chart erased", lambda: not up(sess), 300)
    sess.until_control()


def test_the_window_is_put_back_after_a_screen(core):
    sess = playing(core, "big-takes-its-place-after-a-screen", seen=True)
    sess.until("the chart", lambda: up(sess), 300, seen=True)
    for _ in range(300):                    # to the slot screen, and out
        sess.console.run(1)
        if sess.byte("menu_open"):
            break
    else:
        raise AssertionError("the slot screen did not open")
    sess.screen_up()
    for _ in range(20):
        sess.console.hold("b")
        sess.console.run(4)
        sess.console.hold()
        sess.console.run(8)
        if not sess.byte("menu_open"):
            break
    typed(sess)
    golden("big-takes-its-place-after-a-screen", sess.image(), core)
    sess.press("a")
    sess.until("the chart erased", lambda: not up(sess), 300)
    sess.until_control()
