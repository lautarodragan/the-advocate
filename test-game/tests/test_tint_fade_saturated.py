"""A fade with the saturation in it, on a map full of colours: a frame a
tick, and every colour RM2k's.

The case `tint-fade-saturated`, from the tester's "Commands", goes to the
showcase, map 3 —96 background colours, 16 of the layer above, 48 of the
sprites and the leader's fifteen: as many as a console map comes to—, tints
it at once to (70, 70, 40, 80), fades for 5.3 seconds back to neutral, as
LISA: The First's door between its maps 2 and 3 does, and then for two to
(60, 130, 110, 200), which saturates past neutral and brightens two
channels.

The saturation needs the three channels of a colour at once, so it does not
fit in the tint's tables, and until 2026-12-17 it was worked out colour by
colour with the console's multiplier and divider: some six lines of the
screen each, and the fade ran at two frames and a half a tick here. See
tasks/lisa-the-first-the-fade-into-map-3-runs-at-two-thirds-of-the-speed.md.
"""

from battle import in_the_rom
from play import playing

SHOWCASE = 3
# Where the case is: 1 the first fade asked for, 2 over and the second asked
# for, 3 over.
STAGE = 2340
FADES = (((70, 70, 40, 80), (100, 100, 100, 100), 318),
         ((100, 100, 100, 100), (60, 130, 110, 200), 120))
# RM2k's luminance weights, `saturation_tone`'s: they add up to 65536.
LUMA = (19595, 38470, 7471)


def toned(colour, tint):
    """A fifteen-bit colour under RM2k's tint: the saturation first and then
    each channel, as `ToneBlit`; the same arithmetic as `tint.rs` in
    `rm2k-snes-images`."""
    channels = [colour & 31, colour >> 5 & 31, colour >> 10 & 31]
    *scale, s = tint
    luma = sum(w * c for w, c in zip(LUMA, channels)) >> 16
    out = 0
    for k, (c, value) in enumerate(zip(channels, scale)):
        if s <= 100:
            c = (luma * (100 - s) + c * s) // 100
        elif c >= luma:
            c = min(31, c + (c - luma) * (s - 100) // 100)
        else:
            c = max(0, c - (luma - c) * (s - 100) // 100)
        c = (c * value // 100 if value <= 100
             else 31 - (200 - value) * (31 - c) // 100)
        out |= c << 5 * k
    return out


def shadow(sess):
    """The 256 colours the vblank uploads."""
    raw = sess.console.ram(sess.symbol("cgram_shadow") & 0x1FFFF, 512)
    return [raw[i] | raw[i + 1] << 8 for i in range(0, 512, 2)]


def entries(sess):
    """The CGRAM entries the tint reaches on this map, from its record."""
    with open(sess.cartridge.rom, "rb") as file:
        rom = file.read()
    record = (in_the_rom(sess.symbol("map_table"))
              + sess.word("map_current") * sess.symbol("MAP_STRIDE"))

    def field(name):
        at = record + sess.symbol(name)
        return rom[at] | rom[at + 1] << 8

    out = []
    for first, count in (
            (sess.symbol("CGRAM_BASE"), field("M_MAP_CGRAM")),
            (field("M_ABOVE_FIRST") & 0xFF, field("M_ABOVE_CGRAM")),
            (128, field("M_SPRITE_CGRAM"))):
        out.extend(range(first, first + count))
    return out


def test_a_saturated_fade_loses_no_frame_and_no_colour(core):
    sess = playing(core, "tint-fade-saturated")
    sess.until("on the showcase", lambda: sess.map_() == SHOWCASE
               and not sess.byte("fade"), 600)
    sess.run(5)
    raw, tinted = shadow(sess), entries(sess)
    assert len(tinted) >= 160, (
        "the showcase has %d colours: too few to say anything" % len(tinted))
    for stage, (start, end, count) in enumerate(FADES, 1):
        sess.until("fade %d asked for" % stage,
                   lambda: sess.variable(STAGE) == stage, 200)
        before = sess.console.frame_count
        for k in range(1, count + 1):
            sess.advance()
            if k % 2:
                continue        # the palettes are half built: see
                                # test_tint_fade.py
            # The line, floored as the ROM's `step_channel` floors it.
            tint = [a + (b - a) * k // count for a, b in zip(start, end)]
            now = shadow(sess)
            wrong = [(i, hex(raw[i]), hex(now[i]), hex(toned(raw[i], tint)))
                     for i in tinted if now[i] != toned(raw[i], tint)]
            assert not wrong, (
                "fade %d, frame %d, tint %s: %d colours off, (entry, before, "
                "ROM, RM2k): %s" % (stage, k, tint, len(wrong), wrong[:4]))
        took = sess.console.frame_count - before
        assert took == count, "fade %d: %d ticks took %d frames" % (
            stage, count, took)
