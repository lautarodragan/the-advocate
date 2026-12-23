"""Events a route moved, once it ended: what a tick costs, and that they are
still there for whoever moves them next.

The causeway, map 820, from the guide: the hero lands below the Foreman, whose
page sends twelve pavers one step down, all at once —as many as the runtime
has slots for routes—. The slots stay taken for as long as the map lasts, and
until 2026-12-23 each one did all its work on every tick, its route over: on
The Longing Ribbon's map 7 eleven gates that had closed were a fifth of the
frame, and with the rain the map lagged.

What a tick costs is asked with a load: the Ledger's parallel page counts to
variable 2691, and the furthest it can count with no tick longer than a frame
is what the rest of the tick leaves. It is compared before and after, on the
same map with the same characters, and not against a number, so what the rest
of the engine costs does not matter here.
"""

import pytest

from arrival import guided

CAUSEWAY = 820
PAVERS = 12
FOREMAN = 12            # by the map's order, from zero
LIMIT = 2691            # how far the Ledger counts
SENT, SENT_AGAIN = 3150, 3151
# Where the pavers stand, by the map's order: two rows of six.
START = [(4 + k % 6 + (5 if k % 6 >= 3 else 0), 3 + 6 * (k // 6))
         for k in range(PAVERS)]
MOVED = [(x, y + 1) for x, y in START]


def count_to(sess, limit):
    """Poked and not played: it is a load to measure with, swept."""
    slot = sess.cartridge.variable_slots[LIMIT]
    sess.console.write_ram(sess._ram("FAR_VARIABLES") + 2 * slot,
                           [limit & 0xFF, limit >> 8])


def on_time(sess, limit, ticks=24):
    """Whether, counting to `limit`, no tick is longer than a frame."""
    count_to(sess, limit)
    sess.run(4)
    before = sess.console.frame_count
    sess.run(ticks)
    return sess.console.frame_count - before == ticks


def room(sess):
    """How far the Ledger can count with every tick on time."""
    low, high = 0, 1024
    assert on_time(sess, low), "a tick with nothing to count is already late"
    assert not on_time(sess, high), "the count is no load: %d fits" % high
    while high - low > 1:
        middle = (low + high) // 2
        if on_time(sess, middle):
            low = middle
        else:
            high = middle
    count_to(sess, 0)
    sess.run(4)
    return low


def sent(sess, switch):
    """Talks to the Foreman, and waits for his page to end."""
    for _ in range(20):
        sess.run(2, holding=("a",))
        sess.run(2)
        if sess.running_a_page() or sess.switch(switch):
            break
    sess.until("the Foreman's page over",
               lambda: sess.switch(switch) and sess.has_control(), 300)
    sess.run(40)            # and their walk cycles settled


def rows(sess):
    """{event: (x, y, pose, character)} of the rows it draws, in pixels."""
    sym = sess.cartridge.symbols
    stride = sym["NPC_STRIDE"]
    raw = sess.console.ram(sess._ram("npc_buf"), sess.word("npc_total"))
    return {raw[k + 8]: (raw[k] | raw[k + 1] << 8, raw[k + 2] | raw[k + 3] << 8,
                         raw[k + 12], raw[k + 9])
            for k in range(0, len(raw), stride)}


def places(sess):
    seen = rows(sess)
    return [(seen[k][0] // 16, seen[k][1] // 16) for k in range(PAVERS)]


def test_a_route_that_ended_does_not_cost_the_tick(core):
    sess = guided(core, "Causeway", CAUSEWAY)
    before = room(sess)
    sent(sess, SENT)
    assert places(sess) == MOVED, "the Foreman did not move his pavers"
    after = room(sess)
    print("the Ledger counts to %d before and %d after" % (before, after))
    # A slot at rest is still asked whether it is, on every tick, which is a
    # third of its work: the twelve take a ninth of the count. At full work
    # they took a third of it, and the line goes halfway.
    assert after >= before * 0.8, (
        "with the twelve pavers' routes over the Ledger counts to %d on time, "
        "and before them to %d: they go on costing" % (after, before))


def test_who_rests_is_moved_again(core):
    """At rest, each by another hand: `ChangeEventLocation` the first, a page
    with another character the second, a route that walks and turns the third,
    and one that only turns the fourth. The rest stay where they were."""
    sess = guided(core, "Causeway", CAUSEWAY)
    sent(sess, SENT)
    was = rows(sess)
    sent(sess, SENT_AGAIN)
    now = rows(sess)
    want = list(MOVED)
    want[0] = (8, 2)
    want[2] = (MOVED[2][0], MOVED[2][1] + 1)
    assert places(sess) == want
    assert now[1][3] != was[1][3], "the second kept its character"
    # Poses go by facing, up, right, down and left, and three columns each.
    assert [now[k][2] // 3 for k in range(4)] == [2, 2, 1, 3], now
    assert {k: now[k] for k in range(4, PAVERS)} == {
        k: was[k] for k in range(4, PAVERS)}
