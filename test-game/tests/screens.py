"""The screens whose text the text layer composes —the items, the
equipment—: waiting for it to settle, and looking at a press frame by
frame.

Since 2026-10-03 those screens compose their text while the frame waits for
vblank —see `text_layer.s`—: a press moves the cursor in the vblank, and
the text that changed arrives a few frames later, whole and at once. What a
golden is compared against is the settled screen; that nothing half built
shows in between is what `transition` looks at.

A Blurred Line's `drawing.py`, in the ports, where these came from on
2026-11-30 with the items and equipment tests.
"""

from rm2k_snes_harness import golden
from rm2k_snes_harness.retro import fifteen_bits

from play import tap

# How many frames a screen's text may take to settle.
SETTLE_CAP = 30


def distinct_pixels(one, other):
    """How many pixels differ between two images, at 15 bits."""
    return sum(1 for x, y in zip(fifteen_bits(one), fifteen_bits(other))
               if x != y)


def text_settled(sess):
    """Whether the screen's text says what the screen wrote: the text
    layer is off, or idle with nothing left to upload."""
    return not sess.byte("tl_on") or (sess.byte("TL_IDLE_DONE")
                                      and not sess.byte("TL_UP_N")
                                      and not sess.byte("TL_MAP_DIRTY"))


def settle(sess, cap=SETTLE_CAP):
    """Frames until the screen's text says what the screen wrote; how
    many."""
    for frame in range(cap):
        if text_settled(sess):
            return frame
        sess.console.run(1)
    raise AssertionError("the screen's text did not settle in %d frames" % cap)


def settled(sess):
    """The screen, in RGB, with its text settled."""
    settle(sess)
    return sess.image().convert("RGB")


def compare(sess, name, core, what=None):
    """The screen with its text settled has to be golden `name`; `what`
    says what is looked at, for the message."""
    capture = settled(sess)
    try:
        golden(name, capture, core)
    except AssertionError as red:
        if what is None:
            raise
        raise AssertionError("%s: %s" % (what, red)) from None


def press(sess, button, frames=4):
    """A press in hardware frames, for the screens that stop the clock."""
    tap(sess, button)
    sess.console.run(frames)


def transition(sess, button, watch=30, stays=4, pressed=1, after=None,
               core=None, mask=None):
    """A press of `button`, held `pressed` frames, looked at in every frame
    after it: what each one showed, "before", "after" or how many pixels
    it differs from the screen after. The screen before is the one up at
    the press; the one after, the first other than it that stays, with its
    text settled, for `stays` frames, within `watch`. With `after`, the
    golden the screen after has to be. `mask` is applied to each capture
    before comparing: what changes on its own from frame to frame, painted
    over."""
    mask = mask or (lambda image: image.convert("RGB"))
    before = mask(sess.image())
    captures = []
    still = 0
    for frame in range(watch):
        sess.console.hold(*((button,) if frame < pressed else ()))
        sess.console.run(1)
        captures.append(mask(sess.image()))
        if (len(captures) > 1 and text_settled(sess)
                and distinct_pixels(captures[-1], before)
                and not distinct_pixels(captures[-1], captures[-2])):
            still += 1
        else:
            still = 0
        if still >= stays - 1:
            break
    sess.console.hold()
    if after is not None:
        golden(after, sess.image(), core)
    last = captures[-1]
    seen = []
    for capture in captures:
        if not distinct_pixels(capture, last):
            seen.append("after")
        elif not distinct_pixels(capture, before):
            seen.append("before")
        else:
            seen.append(distinct_pixels(capture, last))
    return seen


def whole(seen, stays=4):
    """Only the screen before, and then only the screen after, which
    arrives and stays."""
    return ("after" in seen and seen[-stays:] == ["after"] * stays
            and all(v == "before" for v in seen[:seen.index("after")]))
