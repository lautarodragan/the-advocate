"""Sound effects a parallel runs: a long one played again before it ends,
and a parallel common event's, on a map whose own pages never play it.

* **The belfry, map 62.** The bell's parallel page plays `Bell` —about three
  seconds, whole— and waits two, in a loop: in RM2k the copies add up, so
  for the second they overlap two bells sound together; easyrpg's
  `GenericAudio::SE_Play` gives each one a free channel of its own. Until
  2026-10-20 the ROM gave the new copy the voice of the one still playing
  it, which lost its tail while the new one started: see `sound_play` in
  runtime/sound_effects.s.
* **The street in the drizzle, map 63.** Common event 36, `Drizzle`,
  parallel on switch 1960, plays `Chime1` every three seconds, and nothing
  on map 63 plays it. A common event is compiled without a map, and until
  2026-10-20 its effects went into no map's audio package, so it played
  nothing: now they go into the packages of the maps where its switch can
  be turned on, and a switch turned on right before a `Teleport` counts
  for the destination. The guide's "Street, drizzling" turns 1960 on and
  teleports, which is the only place it is turned on: see `turned_on` in
  the event compiler's `commons.rs`.

What is looked at is the two effect voices' state in far RAM —`SE_FRAMES`
and `SE2_FRAMES`, see runtime/sound_effects.s—. The rest of the suite runs
without MSU-1, and so does this: voices 7 and 6 are the effects'.

They came from A Blurred Line's suite, in the ports, on 2026-11-30, where
the common event was its `Raining`, on its map 20, which no playthrough
reaches. Its opening's rain on map 1, which one does, stays there.
"""

import json
import os

from audio import in_the_rom
from play import boot, go_to

BELFRY, STREET = 62, 63
BELL = ("Bell", 100, 100, 50)
CHIME = ("Chime1", 100, 100, 50)
# The bell's page: a ring, and two seconds —the `Wait`'s tenths— to the next.
# Five rings with room.
BELFRY_TICKS = 700
# `Drizzle` waits three seconds between chimes: two of them with room.
DRIZZLE_TICKS = 450


def sample_of(sess, sound):
    """The sample byte of `sound`'s row of `sound_table`. The row's index
    comes from `effects.json`, which the converter writes next to the
    cartridge in the order of the compiler's registry."""
    with open(os.path.join(sess.cartridge.directory, "effects.json")) as f:
        sounds = [tuple(s) for s in json.load(f)["sounds"]]
    assert sound in sounds, "the cartridge does not carry %s" % (sound,)
    with open(sess.cartridge.rom, "rb") as f:
        rom = f.read()
    return rom[in_the_rom(sess.symbol("sound_table")) + 7 * sounds.index(sound)]


def voices(sess):
    """{7: (sample, frames left), 6: (...)}, of the voices with an effect: a
    pending one counts whole, since nothing of it has played yet."""
    out = {}
    for voice, name in ((7, "SE_FRAMES"), (6, "SE2_FRAMES")):
        state = sess.console.ram(sess._ram(name), 12)
        frames = state[0] | state[1] << 8
        if state[2]:
            frames = state[10] | state[11] << 8
        if frames:
            out[voice] = (state[5], frames)
    return out


def starts(sess, ticks):
    """[(tick, voice, sample, frames, what that voice had left, the other
    voice)] for each effect that starts in the next `ticks`."""
    out = []
    before = voices(sess)
    for tick in range(ticks):
        sess.advance()
        now = voices(sess)
        for voice, (sample, frames) in now.items():
            if frames > before.get(voice, (0, 0))[1]:
                out.append((tick, voice, sample, frames,
                            before.get(voice, (0, 0))[1],
                            before.get(13 - voice)))
        before = now
    return out


def test_the_returning_bell_does_not_cut_the_previous_one(core):
    """Each new `Bell` takes the voice that is free, and the one still
    ringing ends whole."""
    sess = boot(core)
    go_to(sess, "Belfry")
    sess.until("on the belfry", lambda: sess.map_() == BELFRY
               and sess.has_control(), 600)
    bell = sample_of(sess, BELL)
    seen = starts(sess, BELFRY_TICKS)
    rings = [s for s in seen if s[2] == bell]
    print("starts (tick, voice, sample, frames, left on that voice, the "
          "other):", seen)
    assert len(rings) >= 4, (
        "in %d ticks the bell rang %d times: its parallel page did not run "
        "as expected: %s" % (BELFRY_TICKS, len(rings), seen))
    gaps = [b[0] - a[0] for a, b in zip(rings, rings[1:])]
    assert min(gaps) < rings[0][3], (
        "the bell lasts %d frames and rings again every %s ticks: the copies "
        "never overlap, and this test looks at nothing" % (rings[0][3], gaps))
    for tick, voice, _sample, _frames, left, _other in rings:
        assert not left, (
            "on tick %d the bell rang again on voice %d, which still had %d "
            "frames of the previous one: it cut it off" % (tick, voice, left))
    assert any(other and other[0] == bell for *_, other in rings[1:]), (
        "no ring started with the previous one still sounding: the two "
        "copies never overlapped")


def test_a_parallel_common_events_effect_sounds_where_its_switch_was_turned_on(core):
    """With switch 1960 turned on right before the guide's `Teleport`,
    `Drizzle` plays `Chime1` on the street: its effect is in the map's
    audio package, though no page of the map plays it."""
    sess = boot(core)
    go_to(sess, "Street, drizzling")
    sess.until("on the street", lambda: sess.map_() == STREET
               and sess.has_control(), 600)
    assert sess.switch(1960)
    chime = sample_of(sess, CHIME)
    seen = starts(sess, DRIZZLE_TICKS)
    chimes = [s for s in seen if s[2] == chime]
    assert len(chimes) >= 2, (
        "in %d ticks on the street with switch 1960 on, Drizzle's Chime1 "
        "started %d times: %s" % (DRIZZLE_TICKS, len(chimes), seen))
