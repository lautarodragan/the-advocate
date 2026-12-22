"""A copy of the cartridge that takes the music's IRQ at chosen places, so
that a gap one `irq_music` can land in is tested at every call in it and
not by luck.

On the console the IRQ comes once a frame, on line `IRQ_LINE`, wherever the
main code is by then: whether it lands between two writes that belong
together is timing, and a change anywhere else moves it. Here each call of
a stretch of the runtime is sent through a stub that first does what the
CPU does on an IRQ —pushes the bank, the address and the flags, disables
interrupts and jumps to `irq_music`— and then goes on to the routine. **It
respects the I flag**: where the code has interrupts disabled it forces
nothing, because no IRQ could land there.

A gap with no call in it is reached by the variable written at its start:
`stores` names far variables, and each `sta f:` to one of them in the
stretch takes the IRQ right **after** the write.

The stubs go in one of the cartridge's free banks, so a stretch the boot
runs can be forced too —the title starts a song—. Each keeps in `MUS_LOG`,
the log of `dsp_music`, which only a test that turns it on uses, how many
IRQs it forced, and what the last of them found in the bytes `reads` names.
"""

import os
import shutil

from rm2k_snes_harness import cartridge

import audio

JSL, JML, STA_FAR, RTL = 0x22, 0x5C, 0x8F, 0x6B
FAST = 0x800000
BANK = 0x10000


def _long(address):
    return list(address.to_bytes(3, "little"))


def _runs_from(address):
    """Where in the `.sfc` the code at `address` is read from when it runs:
    the code banks, 0 and 1, go twice in the cartridge and run at their
    fast mirror, which is the other copy."""
    if address >> 16 < 0x40:
        address |= FAST
    return audio.in_the_rom(address)


def _free_bank(data):
    """A bank of the first 4 MB, `$C0` on, with nothing in it."""
    for at in range(0x400000 - BANK, 0, -BANK):
        if data[at:at + BANK].count(data[at]) == BANK:
            return at
    raise AssertionError("the cartridge has no free bank for the stubs")


class Forced:
    """The cartridge at `rom` with every call of each of the `stretches`
    —from a label up to another, `(first, last)`—, and every write there to
    one of the far variables `stores`, through its stub: `rom`, to boot;
    `arm`, which forgets what was forced until then and is called on each
    boot, whose RAM is garbage; and `seen`."""

    def __init__(self, rom, *stretches, stores=(), reads=("music_off",)):
        symbols = cartridge().symbols
        self.symbols = symbols
        self.reads = reads
        with open(rom, "rb") as f:
            data = bytearray(f.read())
        # What a long call in this stretch can name: a routine, at its own
        # address or at its fast mirror's. Never a variable, in the WRAM's
        # banks: the code is read byte by byte, and `ldx #$005C` and the
        # `jsr` after it read as a `jml $7E2000`, which the day a variable
        # was put there got a stub written over them (2026-12-21).
        names = {}
        for name, value in symbols.items():
            if "::" not in name and value >= 0x8000 \
                    and value >> 16 not in (0x7E, 0x7F):
                names.setdefault(value | FAST, name)
        written = {symbols[name]: name for name in stores}
        self.stubs = []             # (name, its bytes in the WRAM)
        self.code = []
        bank = _free_bank(data)
        self.base = 0xC00000 + bank
        for first, last in stretches:
            at, end = _runs_from(symbols[first]), _runs_from(symbols[last])
            found = len(self.stubs)
            while at < end:
                target = int.from_bytes(data[at + 1:at + 4], "little")
                # A `jsl`, or the `jml` a `CALL0` ends in.
                if data[at] in (JSL, JML) and (target | FAST) in names:
                    data[at + 1:at + 4] = _long(self._call_stub(
                        names[target | FAST], target))
                    at += 4
                elif data[at] == STA_FAR and target in written:
                    data[at:at + 4] = [JSL] + _long(self._store_stub(
                        written[target], target))
                    at += 4
                else:
                    at += 1
            assert len(self.stubs) > found, (
                "nothing to force between %s and %s" % (first, last))
        data[bank:bank + len(self.code)] = bytes(self.code)
        with open(rom, "wb") as f:
            f.write(data)
        self.rom = rom

    def _call_stub(self, name, target):
        """The IRQ, and then the routine: its `rtl` goes back to the call."""
        return self._stub(name, [], [JML] + _long(target))

    def _store_stub(self, name, target):
        """The write, the IRQ, and back behind the write."""
        return self._stub(name, [STA_FAR] + _long(target), [RTL])

    def _stub(self, name, before, after):
        seen = self.symbols["MUS_LOG"] + (1 + len(self.reads)) * len(self.stubs)
        start = self.base + len(self.code)
        masked = [0x68, 0x28] + after                   # pla, plp, after
        forced = [
            0xE2, 0x20,                                 # sep #$20
            0xAF] + _long(seen) + [                     # lda f:seen
            0x1A,                                       # inc a
            0x8F] + _long(seen)                         # sta f:seen
        for n, read in enumerate(self.reads, 1):        # lda f: and sta f:
            forced += ([0xAF] + _long(self.symbols[read])
                       + [0x8F] + _long(seen + n))
        forced += [
            0xC2, 0x20,                                 # rep #$20
            0x68,                                       # pla
            0x28,                                       # plp
            0x4B]                                       # phk
        head = before + [
            0x08,                                       # php
            0xC2, 0x20,                                 # rep #$20
            0x48,                                       # pha
            0xA3, 0x03,                                 # lda 3, s: the P
            0x29, 0x04, 0x00,                           # and #$0004
            0xD0, len(forced) + 3 + 1 + 1 + 4 + len(after)]  # bne masked
        back = (start + len(head) + len(forced) + 3 + 1 + 1 + 4) & 0xFFFF
        code = head + forced + [
            0xF4, back & 0xFF, back >> 8,               # pea back
            0x08,                                       # php
            0x78,                                       # sei
            JML] + _long(self.symbols["irq_music"])     # its `rti`, to `back`
        code += after + masked
        self.stubs.append((name, seen))
        self.code += code
        return start

    def arm(self, sess):
        """Counts from zero."""
        sess.console.write_ram(self.symbols["MUS_LOG"] & 0x1FFFF,
                               bytes((1 + len(self.reads)) * len(self.stubs)))

    def seen(self, sess):
        """[(the routine called or the variable written, IRQs forced there,
        and what the last one found in each of `reads`)], in the order of
        the code."""
        return [(name,) + tuple(sess.console.ram(at & 0x1FFFF,
                                                 1 + len(self.reads)))
                for name, at in self.stubs]


def forced_copy(directory, *stretches, **options):
    """`release`, copied to `directory` with the stretches forced."""
    os.makedirs(directory, exist_ok=True)
    rom = os.path.join(directory, os.path.basename(cartridge().rom))
    shutil.copyfile(cartridge().rom, rom)
    return Forced(rom, *stretches, **options)
