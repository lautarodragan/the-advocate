"""A copy of the cartridge that takes the music's IRQ at chosen calls, so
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

The stubs live in the WRAM, in `MUS_LOG`, the log of `dsp_music`, which
only a test that turns it on uses; they are written with the console
running, once the boot's garbage is past. Each keeps two bytes: how many
IRQs it forced, and the `music_off` the last of them found.
"""

import os
import shutil

from rm2k_snes_harness import cartridge

import audio

JSL, JML = 0x22, 0x5C
FAST = 0x800000


def _long(address):
    return list(address.to_bytes(3, "little"))


def _runs_from(address):
    """Where in the `.sfc` the code at `address` is read from when it runs:
    the code banks, 0 and 1, go twice in the cartridge and run at their
    fast mirror, which is the other copy."""
    if address >> 16 < 0x40:
        address |= FAST
    return audio.in_the_rom(address)


class Forced:
    """The calls from label `first` up to label `last` of `release`, copied
    to `directory`/`release`'s name with every one through its stub: `rom`,
    to boot, and `arm`, to call before that stretch runs, on each boot."""

    def __init__(self, rom, first, last):
        symbols = cartridge().symbols
        self.symbols = symbols
        with open(rom, "rb") as f:
            data = bytearray(f.read())
        # What a long call in this stretch can name: a routine, at its own
        # address or at its fast mirror's.
        names = {}
        for name, value in symbols.items():
            if "::" not in name and value >= 0x8000:
                names.setdefault(value | FAST, name)
        begin, end = _runs_from(symbols[first]), _runs_from(symbols[last])
        self.stubs = []             # (name, its address in the WRAM)
        self.code = []
        at = begin
        while at < end:
            target = int.from_bytes(data[at + 1:at + 4], "little")
            # A `jsl`, or the `jml` a `CALL0` ends in.
            if data[at] in (JSL, JML) and (target | FAST) in names:
                data[at + 1:at + 4] = _long(self._stub(
                    names[target | FAST], target))
                at += 4
            else:
                at += 1
        assert self.stubs, "no call between %s and %s" % (first, last)
        with open(rom, "wb") as f:
            f.write(data)
        self.rom = rom

    def _stub(self, name, target):
        base = self.symbols["MUS_LOG"] + len(self.code)
        seen = base                 # the two bytes it keeps, in front
        start = base + 2
        masked = [0x68, 0x28, JML] + _long(target)      # pla, plp, jml
        forced = [
            0xE2, 0x20,                                 # sep #$20
            0xAF] + _long(seen) + [                     # lda f:seen
            0x1A,                                       # inc a
            0x8F] + _long(seen) + [                     # sta f:seen
            0xAF] + _long(0x7E0000 | self.symbols["music_off"]) + [
            0x8F] + _long(seen + 1) + [                 # sta f:seen + 1
            0xC2, 0x20,                                 # rep #$20
            0x68,                                       # pla
            0x28,                                       # plp
            0x4B]                                       # phk
        head = [
            0x08,                                       # php
            0xC2, 0x20,                                 # rep #$20
            0x48,                                       # pha
            0xA3, 0x03,                                 # lda 3, s: the P
            0x29, 0x04, 0x00,                           # and #$0004
            0xD0, len(forced) + 3 + 1 + 1 + 4 + 4]      # bne masked
        back = (start + len(head) + len(forced) + 3 + 1 + 1 + 4) & 0xFFFF
        code = head + forced + [
            0xF4, back & 0xFF, back >> 8,               # pea back
            0x08,                                       # php
            0x78,                                       # sei
            JML] + _long(self.symbols["irq_music"]) + [
            JML] + _long(target)                        # back: jml target
        code += masked
        self.stubs.append((name, seen))
        self.code += [0, 0] + code
        assert len(self.code) <= self.symbols["MUS_LOG_LENGTH"], (
            "the stubs do not fit in MUS_LOG")
        return start

    def arm(self, sess):
        """Writes the stubs in the running console's WRAM."""
        sess.console.write_ram(self.symbols["MUS_LOG"] & 0x1FFFF, self.code)

    def seen(self, sess):
        """[(routine, IRQs forced at its call, the `music_off` the last one
        found)], in the order of the code."""
        result = []
        for name, at in self.stubs:
            times, off = sess.console.ram(at & 0x1FFFF, 2)
            result.append((name, times, off))
        return result


def forced_copy(directory, first, last):
    """`release`, copied to `directory` with its calls forced."""
    os.makedirs(directory, exist_ok=True)
    rom = os.path.join(directory, os.path.basename(cartridge().rom))
    shutil.copyfile(cartridge().rom, rom)
    return Forced(rom, first, last)
