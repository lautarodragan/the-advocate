"""Whether a character steps in place is its current page's to say.

RM2k's `animation_type` 1 and 3 make an event that stands run its walk
cycle, and `SetupFromPage` takes it from each new page: one whose page stops
it goes to its middle column and stays there, and one whose page starts it
starts. Until 2026-12-19 it was decided once, from the page the map loads
with: in The Frozen World's Bazaar Stopped, map 9, a switch stops time and
its people went on stepping, which taro saw playing.

The parade, map 470. The Clock, in front of the hero, turns 2740 over:

* *Stops* steps in place and stops. *Goes on* and *Goes on too* are its
  twins, with a single page, and go on, together, as in RM2k.
* *Held* stops on a page with a fixed graphic, whose column is the left one.
* *Walker* walks from side to side, and stands still from then on.

The Bell, on his left, turns 2741 over: *Starts* stands still and begins to
step; *Stands*, with the same drawing, does not. The Order, on his right,
sends *Drilled* a route: it steps in place before it, in the middle of it
and after it, for it is its page that says so.

The drill, map 471, is what does not fit at once: fourteen dancers, with
eight poses in the upload queue and twelve route slots. The Clock stops all of
them on the same frame, and the Order sends each one a route in turn, so the
first ones give their slot up and step on without it.

What each one shows is read from the screen: the pixels around its cell,
over two whole cycles.
"""

from play import boot, go_to

PARADE, DRILL = 470, 471
# At the pages' speed a cycle is four columns of sixteen ticks at the most,
# as `anim_continues` has it; two of them, and some.
CYCLES = 140
# From a page's change until who stops has reached its column.
SETTLE = 40
STOPS, GOES_ON, GOES_ON_TOO, HELD, WALKER, STARTS, STANDS, DRILLED = range(8)
DANCERS = range(14)
HALTED, JOINED = 2740, 2741
NPC_BYTES = 16
STEPS = 0x80                        # in a row's +13: `row_steps`
ROUTE_SLOTS, ROUTE_SLOT_BYTES, NO_EVENT = 12, 32, 0xFF
MIDDLE, LEFT = 1, 0
UP, DOWN = 0, 2


def rows(sess):
    """Each event's row of the NPC table, by its index in the map."""
    table = bytes(sess.console.ram(sess.symbol("npc_buf") & 0x1FFFF,
                                   sess.word("npc_total")))
    return {table[k + 8]: table[k:k + NPC_BYTES]
            for k in range(0, len(table), NPC_BYTES)}


def pose(sess, event):
    """The direction and the column it is drawn with."""
    return divmod(rows(sess)[event][12], 3)


def slots(sess):
    """The events that have a route slot."""
    table = bytes(sess.console.ram(sess.symbol("route_ev") & 0x1FFFF,
                                   ROUTE_SLOTS * ROUTE_SLOT_BYTES))
    return set(table[::ROUTE_SLOT_BYTES]) - {NO_EVENT}


def drawing(sess, image, event):
    """The 24x32 pixels it is drawn in."""
    row = rows(sess)[event]
    x = (row[0] | row[1] << 8) - sess.word("screen_x") - 4
    y = (row[2] | row[3] << 8) - sess.word("camera_y") - 16
    return image.crop((x, y, x + 24, y + 32)).tobytes()


def shown(sess, events):
    """The different drawings each of `events` shows in two cycles, and
    whether all of them were the same on every tick."""
    seen = {event: set() for event in events}
    together = True
    for _ in range(CYCLES):
        sess.run(1)
        image = sess.image().convert("RGB")
        now = [drawing(sess, image, event) for event in events]
        for event, what in zip(events, now):
            seen[event].add(what)
        together = together and len(set(now)) == 1
    return {event: len(what) for event, what in seen.items()}, together


def arrive(core, label, where):
    sess = boot(core)
    go_to(sess, label)
    sess.until("control", lambda: sess.map_() == where and sess.has_control(), 600)
    return sess


def pull(sess, side, switch):
    """Faces `side` and turns `switch` over with A."""
    before = sess.switch(switch)
    sess.run(4, holding=(side,))
    for _ in range(4):
        sess.press("a")
        if sess.switch(switch) != before:
            break
    assert sess.switch(switch) != before, "A did not turn %d over" % switch
    sess.run(SETTLE)


def test_a_page_stops_who_stepped_in_place(core):
    sess = arrive(core, "Parade", PARADE)
    crowd = (STOPS, GOES_ON, GOES_ON_TOO, HELD, DRILLED)
    moving, _ = shown(sess, crowd)
    assert all(n >= 3 for n in moving.values()), (
        "before the Clock someone does not step: %s" % moving)
    pull(sess, "up", HALTED)
    halted, _ = shown(sess, crowd + (WALKER,))
    assert (halted[STOPS], halted[HELD], halted[WALKER]) == (1, 1, 1), (
        "their page stands still and they went on stepping: drawings %s" % halted)
    assert pose(sess, STOPS) == (DOWN, MIDDLE)
    assert pose(sess, WALKER)[1] == MIDDLE
    assert pose(sess, HELD) == (DOWN, LEFT), (
        "the page with a fixed graphic does not show its own column")
    twins, together = shown(sess, (GOES_ON, GOES_ON_TOO))
    assert min(twins.values()) >= 3, "one stopping stopped its twins: %s" % twins
    assert together, "the two that go on are the same and step apart"
    # And back: the page that steps is the active one again.
    pull(sess, "up", HALTED)
    again, _ = shown(sess, crowd)
    assert all(n >= 3 for n in again.values()), (
        "back on the page that steps, someone stands still: %s" % again)


def test_a_page_starts_who_stood_still(core):
    sess = arrive(core, "Parade", PARADE)
    before, _ = shown(sess, (STARTS, STANDS))
    assert before == {STARTS: 1, STANDS: 1}
    pull(sess, "left", JOINED)
    after, _ = shown(sess, (STARTS, STANDS))
    assert after[STARTS] >= 3, "its page steps in place and it stands still"
    assert after[STANDS] == 1, "another one's page made it step"
    pull(sess, "left", JOINED)
    back, _ = shown(sess, (STARTS, STANDS))
    assert back == {STARTS: 1, STANDS: 1}
    assert pose(sess, STARTS) == (DOWN, MIDDLE)


def test_a_route_does_not_stop_who_steps_in_place(core):
    sess = arrive(core, "Parade", PARADE)
    sess.run(4, holding=("right",))
    columns = set()
    for _ in range(4):
        sess.press("a")
        if pose(sess, DRILLED)[0] == UP:
            break
    while pose(sess, DRILLED)[0] == UP:
        columns.add(pose(sess, DRILLED)[1])
        sess.run(1)
    assert columns == {0, 1, 2}, "waiting in its route it showed columns %s" % columns
    sess.run(SETTLE)
    after, _ = shown(sess, (DRILLED,))
    assert pose(sess, DRILLED)[0] == DOWN
    assert after[DRILLED] >= 3, "its route ended and it stopped stepping"


def test_more_than_fit_stop_and_take_a_route(core):
    sess = arrive(core, "Drill", DRILL)
    before, _ = shown(sess, DANCERS)
    assert min(before.values()) >= 3, "someone does not dance: %s" % before
    pull(sess, "up", HALTED)
    halted, _ = shown(sess, DANCERS)
    assert set(halted.values()) == {1}, "someone did not stop: %s" % halted
    assert {pose(sess, k) for k in DANCERS} == {(DOWN, MIDDLE)}
    pull(sess, "up", HALTED)
    turned = set()
    sess.run(4, holding=("right",))
    sess.press("a")
    for _ in range(14 * 12):
        turned |= {k for k in DANCERS if pose(sess, k)[0] == UP}
        sess.run(1)
    assert turned == set(DANCERS), "the Order did not reach %s" % (set(DANCERS) - turned)
    sess.until("the Order's end", sess.has_control, 600)
    after, _ = shown(sess, DANCERS)
    assert min(after.values()) >= 3, (
        "who gave its route slot up stopped stepping: %s" % after)
    # Once more with the slots taken: the page stops and starts who has one
    # too, and it steps from its slot alone, not from its row as well, which
    # would ask for two poses on the same frame.
    pull(sess, "up", HALTED)
    halted, _ = shown(sess, DANCERS)
    assert set(halted.values()) == {1}, "someone did not stop: %s" % halted
    pull(sess, "up", HALTED)
    again, _ = shown(sess, DANCERS)
    assert min(again.values()) >= 3, "someone does not dance: %s" % again
    slotted = slots(sess)
    by_row = {k for k in DANCERS if rows(sess)[k][13] & STEPS}
    assert len(slotted) == ROUTE_SLOTS and by_row == set(DANCERS) - slotted, (
        "with a slot: %s; stepping by their row: %s" % (slotted, by_row))
