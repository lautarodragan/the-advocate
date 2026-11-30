"""The full refresh, with an autostart running, looks at every page.

`pick_with_filter` does the refresh's two passes: the short one, which looks
only at the events with autostarts, and the full one, which also looks at
the ones that have their own route or a graphic per page. It decided which
one it was with an `ldx only_auto` with X in 16 bits, which also took
`auto_n`, the byte next to it. With some autostart active `auto_n` is not
zero, so the full one filtered like the short one, and the events without
autostarts did not pick a page while the autostart lasted.

taro saw it in A Blurred Line's escape from the roof: after choosing the
car, the cutscene that starts on arriving ran with the screen black, and in
RM2k the car is there. It was born with the split refresh, in `348cf58`.

The case `refresh-with-autostart`, from the tester's "Commands", turns on
switch 1202 and lands on the workshop, map 24, with the Director's page 9,
an autostart that waits two seconds. The Called (13,10) shows on 1202, and
the Uncalled (15,10) on 1203, which stays off: the Called is drawn and the
Uncalled is not, while the autostart runs. Without the fix neither is: no
pass looked at their pages.

It came from A Blurred Line's suite, in the ports, on 2026-11-30, where it
was the cars of its map 4.
"""

from workshop import arrived


def drawn(sess):
    """Whether each of the map's rows of characters is drawn, by its X in
    pixels: the converter does not order the rows like the events. +14 of a
    row is zero when its active page draws nothing."""
    stride = sess.symbol("NPC_STRIDE")
    size = sess.word("npc_total")
    rows = sess.console.ram(sess.symbol("npc_buf"), size)
    return {rows[k] | rows[k + 1] << 8: rows[k + 14]
            for k in range(0, size, stride)}


def test_the_called_one_shows_up_during_the_autostart(core):
    sess = arrived(core, "refresh-with-autostart")
    sess.run(10)
    assert sess.running_a_page(), "the autostart is not running: this looks at nothing"
    seen = drawn(sess)
    called, uncalled = seen.get(13 * 16, 0), seen.get(15 * 16, 0)
    assert called and not uncalled, (
        "the Called is drawn: %s, the Uncalled: %s" % (called, uncalled))
