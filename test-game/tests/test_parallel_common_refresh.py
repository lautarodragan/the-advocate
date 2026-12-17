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

The Candle needs the refresh to schedule nothing, too: RM2k's `RefreshPage`
does not, and until 2026-12-17 the one the Lighter's last command owes marked
it at once, in the Lighter's frame, before Snuffer's could turn it off. What
that mark also did, and has to be done, is the compline, map 163: an event
already waiting whose page is still the same keeps its turn, because
`RefreshPage` returns before `ClearWaitingForegroundExecution`. Its Reader
and its Server, two autostart pages, wait from the same frame; the Reader
turns a switch on, which refreshes, and the Server starts right after it, in
that frame: both copy the same count of the Bell's, a parallel page that
counts frames, to 2266 and 2267. Desert Nightmare's menus lean on it.

Seen red with the mark taken out and nothing in its place: the Server copied
one more than the Reader. The task is
`an-autostart-page-a-refresh-activates-starts-in-that-frame`.
"""

from arrival import guided

VESPERS, COMPLINE = 147, 163
TALLY, ECHO_COPY, CANDLE = 2212, 2215, 2217
READER, SERVER = 2266, 2267


def test_a_parallel_common_event_s_write_is_seen_on_its_frame(core):
    sess = guided(core, "Vespers", VESPERS)
    sess.run(30)
    assert sess.variable(TALLY) == 1, "Tally ran %d frames" % sess.variable(TALLY)
    assert sess.variable(ECHO_COPY) == 1, (
        "the Echo started on Tally's frame %d, not its first" % sess.variable(ECHO_COPY))


def test_a_page_a_parallel_common_event_turns_off_never_starts(core):
    sess = guided(core, "Vespers", VESPERS)
    sess.run(30)
    assert sess.variable(CANDLE) == 0, (
        "the Candle started %d times after Snuffer turned its switch off"
        % sess.variable(CANDLE))


def test_a_page_already_waiting_keeps_its_turn_through_a_refresh(core):
    sess = guided(core, "Compline", COMPLINE)
    sess.run(30)
    read, served = sess.variable(READER), sess.variable(SERVER)
    assert read, "the Reader did not start"
    assert served == read, (
        "the Server started on the Bell's frame %d, and the Reader, waiting "
        "since the same one, on %d" % (served, read))
