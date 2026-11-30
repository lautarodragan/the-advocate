"""The battle's transition covers the loading of the audio package.

On entering a battle its audio package is uploaded, and on leaving the map's
is uploaded again: almost the whole ARAM each time. Until 2026-09-26 that
looked like a frozen screen —the map on entering, the battle on leaving—;
since then the transition turns the screen off before loading and back on
afterwards. See `runtime/battle_fade.s`.

What is checked is exactly that: **every frame in which the package
advances looks black**. That the package advances is told by `PKG_DEST` and
`PKG_S` —where the sample being uploaded goes and which one it is—, which
change throughout the whole load and at no other moment. Black is really
black: no channel of any pixel above zero. And the map goes to black
turning into blocks, the same ramp as the battle when it ends (taro's, from
2026-09-30, and not RM2k's: the database asks for the zoom).

No golden can see this: what happens inside the transition falls between
two captures. The battle is the arena's Sentry. It was A Blurred Line's, at
its droid, until 2026-11-30.
"""

from battle import Fight, face, to_the_arena
from play import boot

SENTRY = 18


class Recorder:
    """Runs one hardware frame at a time and notes, for each one, whether
    the screen looked black and whether the audio package advanced."""

    def __init__(self, sess, threshold=0.75):
        self.sess = sess
        self.threshold = threshold
        self.frames = []
        self.mosaics = []
        self._package = self._read_package()

    def _read_package(self):
        c = self.sess.console
        return (bytes(c.ram(self.sess._ram("PKG_DEST"), 2))
                + bytes(c.ram(self.sess._ram("PKG_S"), 2)))

    def frame(self, *buttons):
        self.sess.console.hold(*buttons)
        self.sess.console.run(1)
        image = self.sess.image()
        black = max(image.tobytes()) == 0
        self.mosaics.append(
            None if black else mosaic_size(image, self.threshold))
        package = self._read_package()
        self.frames.append((black, package != self._package))
        self._package = package

    def play_frames(self, button="a"):
        for _ in range(2):
            self.frame(button)
        for _ in range(2):
            self.frame()

    def loading(self):
        return [n for n, (_, advances) in enumerate(self.frames) if advances]

    def visible_while_loading(self):
        return [n for n, (black, advances) in enumerate(self.frames)
                if advances and not black]


def at_the_sentry(core):
    sess = boot(core)
    to_the_arena(sess)
    face(sess, SENTRY)
    return sess


def _enter(sess, limit=2000):
    recorder = Recorder(sess)
    recorder.play_frames("a")         # talk to the Sentry
    for _ in range(limit):
        if sess.byte("menu_open"):
            return recorder
        if sess.byte("msg_open"):
            recorder.play_frames("a")
        else:
            recorder.frame()
    raise AssertionError("the battle did not open")


def _leave(sess, limit=600):
    f = Fight(sess)
    f.wait("COMMAND")
    for _ in range(30):
        if f.mode() == "END":
            break
        f.turn(sum(1 for k in range(3) if f.combatant_hp(k)))
    f.wait("END")
    laps = sess.word("ticks")
    # 95 % of the lines: the battle has no sprites, so a frame with mosaic
    # meets it on every line, and one without it is broken by the text.
    recorder = Recorder(sess, threshold=0.95)
    recorder.play_frames("a")         # the victory message
    for _ in range(limit):
        if sess.word("ticks") != laps:
            return recorder             # the map is running again
        recorder.frame()
    raise AssertionError("the map did not run again")


def test_the_load_when_entering_the_battle_looks_black(core):
    recorder = _enter(at_the_sentry(core))
    assert recorder.loading(), \
        "no audio package was seen being uploaded on entering the battle"
    visible = recorder.visible_while_loading()
    assert not visible, (
        "the battle's package is uploaded with the screen in view in %d of "
        "%d frames" % (len(visible), len(recorder.loading())))


def test_the_load_when_returning_to_the_map_looks_black(core):
    sess = at_the_sentry(core)
    _enter(sess)
    recorder = _leave(sess)
    assert recorder.loading(), \
        "no audio package was seen being uploaded on returning from the battle"
    visible = recorder.visible_while_loading()
    assert not visible, (
        "the map's package is uploaded with the screen in view in %d of "
        "%d frames" % (len(visible), len(recorder.loading())))


def mosaic_size(image, threshold=0.75):
    """The side of the mosaic blocks seen in `image`, or 1 if there is none:
    with blocks of side `n`, on a line a pixel can only differ from the one
    on its left at the columns that are multiples of `n`. Counted per line,
    on almost every line: sprites are not pixelated —see `battle_fade.s`—."""
    width, height = image.size
    pixels = image.load()
    lines = []
    for y in range(height):
        changes = [x for x in range(1, width)
                   if pixels[x, y] != pixels[x - 1, y]]
        if changes:
            lines.append(changes)
    if not lines:
        return 1
    for side in range(16, 1, -1):
        agreeing = sum(all(x % side == 0 for x in changes)
                       for changes in lines)
        if agreeing >= threshold * len(lines):
            return side
    return 1


def _before_black(recorder):
    first = recorder.mosaics.index(None)
    sides = []
    for side in reversed(recorder.mosaics[:first]):
        if side == 1:
            break
        sides.append(side)
    return sides[::-1]


def test_the_entrance_covers_the_map_with_the_exits_mosaic(core):
    sess = at_the_sentry(core)
    entering = _before_black(_enter(sess))
    leaving = _before_black(_leave(sess))
    assert leaving, "the battle did not end in mosaic: the test measures nothing"
    assert entering == leaving, (
        "the map is not covered with the exit's frames: on entering %s, on "
        "leaving %s" % (entering, leaving))
