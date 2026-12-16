"""What a parallel common event writes refreshes the pages before the map's
events look at them, on the vespers, map 147.

`Game_Map::Update` in easyrpg-player runs `UpdateCommonEvents` and then
`UpdateMapEvents`, and each interpreter's `Update` ends with `if
(Game_Map::GetNeedRefresh()) Game_Map::Refresh();`: so a switch a parallel
common event turns on or off has changed the active pages **before** the
map's events run `CheckEventAutostart` in that same frame. Until
2026-12-15 the ROM refreshed only at the start of the next frame —see
`map_events` in the runtime's `event_pages.s`, and the task
`a-parallel-common-events-write-refreshes-pages-a-frame-late`—.

On arrival the Lighter, an autostart page, turns on 2023 and 2026 and goes
quiet. On the next frame two parallel common events run:

* Tally (146), on 2023, counts its frames in variable 2212 and turns on
  2024, which the Echo's autostart page asks for. The Echo copies the count
  to 2215 and turns 2023 and 2024 off: in RM2k it starts on Tally's first
  frame, so it copies 1.
* Snuffer (147), on 2026, turns 2026 off, which the Candle's autostart page
  asks for: in RM2k the Candle never starts, and its count, 2217, stays 0.

Seen red with the tools of 26846bf1, before the change: the Echo copied 2,
a frame late, and the Candle counted 1, a start too many.

The Candle still starts once: the refresh that the Lighter's last command
owes marks it at once, in the Lighter's frame, before Snuffer's frame
could turn it off; RM2k's `RefreshPage` schedules nothing. Without that
mark Desert Nightmare's menus lost their frame, so it stays until the
task `an-autostart-page-a-refresh-activates-starts-in-that-frame` finds
what they lean on; the Candle's half waits for it, as an `xfail`.
"""

import pytest

from arrival import guided

VESPERS = 147
TALLY, ECHO_COPY, CANDLE = 2212, 2215, 2217


def test_a_parallel_common_event_s_write_is_seen_on_its_frame(core):
    sess = guided(core, "Vespers", VESPERS)
    sess.run(30)
    assert sess.variable(TALLY) == 1, "Tally ran %d frames" % sess.variable(TALLY)
    assert sess.variable(ECHO_COPY) == 1, (
        "the Echo started on Tally's frame %d, not its first" % sess.variable(ECHO_COPY))


@pytest.mark.xfail(strict=True, reason=(
    "an-autostart-page-a-refresh-activates-starts-in-that-frame: the refresh "
    "marks the Candle in the Lighter's frame"))
def test_a_page_a_parallel_common_event_turns_off_never_starts(core):
    sess = guided(core, "Vespers", VESPERS)
    sess.run(30)
    assert sess.variable(CANDLE) == 0, (
        "the Candle started %d times after Snuffer turned its switch off"
        % sess.variable(CANDLE))
