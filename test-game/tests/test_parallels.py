"""The list of events with a parallel page follows the active page.

Each parallel's page travels **in the list**, which `apply_pages` rebuilds
whole when the pages are refreshed —where RM2k computes it, in
`Game_Map::Refresh`—, and not once per parallel and per frame: until
2026-09-13 each parallel resolved its page again every frame, and with the
tenth one A Blurred Line's Lazer Teeth's HQ dropped to 30 fps.

So **the list has to keep changing when the active page changes.** If an
event stops having a parallel page and stays in the list, its old page keeps
running forever; if a page becomes parallel with the map already loaded and
nobody records it, it never starts. Nothing else guards it.

The case `parallels`, from the tester's "Maps", lands on the vault, map 25,
whose Sentry (index 0) and Spy (1) have a parallel first page and a second
one on switches 1204 and 1205, a touch and an action one. The Lever's
autostart, chosen by variable 2284, waits a second, turns on 1204, a second,
1205, a second, turns both off, and notes each step in variable 2285: the
Sentry leaves the list, then the Spy, and both come back.

**And what it costs: the frame.** The street, map 63, has fourteen doors,
each with a parallel page that reads its own place and the hero's into
variables and compares them every frame —A Blurred Line's lights did the
same—. With the page resolved every frame the tenth
parallel overran the frame and the map dropped to 30 fps all at once:
there is no 45, missing the vblank costs the whole frame.

It came from A Blurred Line's suite, in the ports, on 2026-11-30, where it
turned the switches of its map 11 from outside, and walked the Lazer
Teeth's HQ, which no playthrough reaches.
"""

from play import boot, go_to, playing

VAULT = 25
STREET = 63
# The guide leaves the hero at the street's left end, facing right; the
# camera starts scrolling at once.
WALK_FROM, WALK_TO = 8, 20
SENTRY, SPY = 0, 1
STEP = 2285


def list_of(sess):
    """The event indices the ROM has recorded as parallel."""
    n = sess.byte("pair_n")
    stride = sess.symbol("PAIR_LIST_BYTES")
    data = sess.console.ram(sess.symbol("FAR_PAIR_LIST"), n * stride)
    return sorted(data[i * stride] for i in range(n))


def after_step(sess, step):
    """The list a few ticks after the Lever notes `step`: the refresh is
    the next frame's."""
    sess.until("step %d" % step, lambda: sess.variable(STEP) == step, 200)
    sess.run(3)
    return list_of(sess)


def test_the_list_follows_the_active_page(core):
    sess = playing(core, "parallels")
    sess.until("on the vault", lambda: sess.map_() == VAULT
               and not sess.byte("fade"), 600)
    sess.run(3)
    everyone = list_of(sess)
    assert SENTRY in everyone and SPY in everyone, (
        "the Sentry and the Spy start with their parallel page active: %s"
        % everyone)
    assert after_step(sess, 1) == [e for e in everyone if e != SENTRY], \
        "with switch 1204 the Sentry goes to its touch page"
    assert after_step(sess, 2) == [e for e in everyone
                                   if e not in (SENTRY, SPY)], \
        "and with 1205 the Spy goes to its action one"
    assert after_step(sess, 3) == everyone, \
        "with both off, both parallels are the active ones again"


def test_fourteen_parallels_fit_in_the_frame_while_walking(core):
    """Loop laps against hardware frames, which is what `ticks` lets one
    ask, walking the street with the doors on screen and the camera
    scrolling: with the page resolved every frame A Blurred Line's HQ gave
    90 out of 180 —a flat 30.00 fps—, and with the list 180. The floor is
    150 and not 180 so that one extra frame does not paint red what works:
    what this guards is the drop to half, which is what is seen while
    playing."""
    sess = boot(core)
    go_to(sess, "Street")
    sess.until("on the street", lambda: sess.map_() == STREET
               and sess.has_control(), 600)
    assert sess.cell()[0] == WALK_FROM
    parallels = sess.byte("pair_n")
    assert parallels >= 10, (
        "the street has fourteen parallels and the ROM lists %d" % parallels)
    sess.run(30)
    before = sess.word("ticks")
    sess.console.hold("right")
    for _ in range(180):
        sess.console.run(1)
        if sess.cell()[0] >= WALK_TO:
            sess.console.hold()
    sess.console.hold()
    laps = sess.word("ticks") - before
    assert sess.cell()[0] > WALK_FROM + 4, (
        "the hero should have walked along the street, and they are at x %d"
        % sess.cell()[0])
    assert laps > 150, (
        "the street did %d laps in 180 frames (%.2f fps): the parallels "
        "are missing the frame" % (laps, laps * 60.0 / 180))
