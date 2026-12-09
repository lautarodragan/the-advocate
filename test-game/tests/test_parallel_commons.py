"""The parallel common events: each one with its interpreter, every frame
while its switch is on —or always, if it has none—, before the map's
parallel pages. It is easyrpg's `Game_Map::UpdateCommonEvents`, and in the
ROM `compar_tick`, in `runtime/common_events.s`.

The game's own, which a person reaches by playing:

* 33, `Forbidding`, **without a switch**: forbids saving whenever switch
  1957 is on; and 34, `Allowing`, on switch 1958, allows it. Both are
  **pure** —`commons::pure` in the event compiler—: they only read switches
  and only write a permission, so the ROM runs them on the frame after what
  they read or write changes, not every frame. The tester's
  `saving-by-commons` turns them on and off from the meadow, which allows
  saving, and notes each step in variable 2391;
* 35, `Errand`, on switch 1959, which the belfry's messenger turns on: it
  **turns its own switch off** and only then opens two messages. With the
  switch off the interpreter does not run any more, so it stays frozen on
  the second message, which does not come out; turning it on again resumes
  from there and not from the beginning. It is easyrpg's
  `Game_CommonEvent::Update`, and what both RPG_RTs do, the 2000 one and the
  2015 one, looked at with Wine on a copy of A Blurred Line with this same
  pattern. The message is **its own**: the recorded owner is it and not the
  foreground.

The mill's 7, `Millstone`, frozen and resumed between its waits, is
`test_mill.py`; entering a map that forbids saving with `Allowing` on is
`test_map_permissions.py`.

They came from A Blurred Line's suite, in the ports, on 2026-11-30, where
they were its 2 `DisableSaving`, 8 `EnableSaving` and 1
`TalanLateForWork`, on its map 5, which no playthrough reaches.
"""

import json
import os

from rm2k_snes_harness import cartridge

from play import boot, go_to, playing

SAVE = 0x01
STEP = 2391
ERRAND = 35
ERRANDS_SWITCH = 1959
BELFRY = 62
# A common event's trigger in the dump: `automatic`, `parallel` or `call`.
PARALLEL = "parallel"


def saving_forbidden(sess):
    return bool(sess.byte("FAR_ACCESS") & SAVE)


def at_step(sess, step):
    """Whether saving is forbidden three ticks after the case notes `step`:
    a pure common event runs on the frame after the change."""
    sess.until("step %d" % step, lambda: sess.variable(STEP) == step, 300)
    sess.run(3)
    return saving_forbidden(sess)


def test_pure_commons_forbid_and_allow_saving(core):
    sess = playing(core, "saving-by-commons")
    assert not at_step(sess, 1), "the meadow allows saving"
    assert at_step(sess, 2), (
        "with 1957 on, common event 33, which has no switch, did not forbid "
        "saving: it does not run, or it did not wake up when 1957 changed")
    assert not at_step(sess, 3), (
        "with 1957 off and 1958 on, common event 34 did not allow saving")
    assert not at_step(sess, 4), (
        "a page forbade saving with 1958 on, and common event 34 did not allow "
        "it again on the next frame: a page's permission has to wake the pure "
        "ones")
    assert at_step(sess, 5), (
        "with 1958 off a page forbade saving, and something allowed it again")


def compar_index(number):
    """Where common event `number` is in the ROM's table of parallel ones:
    by number, those with commands —`parallel_commons` in the event
    compiler—."""
    path = os.path.join(cartridge().dump, "db", "commonevents.json")
    with open(path) as f:
        commons = json.load(f)
    parallel = sorted(c["id"] for c in commons
                      if c.get("trigger") == PARALLEL
                      and c.get("event_commands"))
    return parallel.index(number)


def cursor(sess, index):
    """The cursor of the parallel common event at `index`: the first two
    bytes of its state, in `compar_state`."""
    where = sess._ram("compar_state") + index * sess.symbol("COMPAR_ENTRY")
    return int.from_bytes(sess.console.ram(where, 2), "little")


def send_the_errand(sess):
    """A on the messenger, until the errand's message is up."""
    for _ in range(6):
        sess.press("a")
        if sess.switch(ERRANDS_SWITCH) or sess.byte("msg_open"):
            break
    sess.until("the errand's message", sess.box_up, 300)


def test_switched_off_by_itself_it_freezes_and_resumes_where_it_was(core):
    sess = boot(core)
    go_to(sess, "Belfry")
    sess.until("on the belfry", lambda: sess.map_() == BELFRY
               and sess.has_control(), 600)
    sess.walk_until_blocked("up")
    index = compar_index(ERRAND)
    send_the_errand(sess)
    assert sess.byte("msg_owner") == sess.symbol("PAIR_COMMON") + index, (
        "the message was not put in the parallel common event's name")
    assert not sess.switch(ERRANDS_SWITCH), "it did not turn off its switch"
    frozen = cursor(sess, index)
    # The first message closed with one A.
    for _ in range(6):
        sess.press("a")
        if not sess.byte("msg_open"):
            break
    sess.run(60)
    assert not sess.byte("msg_open"), (
        "with its switch off it kept running and opened the second message")
    assert cursor(sess, index) == frozen
    send_the_errand(sess)
    assert cursor(sess, index) > frozen, (
        "on turning it on again it started from the beginning")
