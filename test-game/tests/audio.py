"""What the music tests ask the cartridge: which song is which, which
samples a song needs, which ones are in ARAM, where the stream is and at
which level it plays.

**Silence does not change a pixel**, so none of this is looked at on the
screen: the goldens give zero with the music mute. What the ROM says it
plays is read from its RAM, and what that needs from its tables in the
cartridge —never recomputed with the music compiler, which would be a
second answer that can be wrong the same way—. A Blurred Line's `Session`
in the ports, `tests/harness/console.py`, is where these came from.
"""

import os

# The effects' entries in `samples_in_aram`: from `SE_FIRST` on, the
# directory's places are shared by the effects, so the place does not say
# which one is there; it comes out as this plus the effect's number.
EFFECT = 1000


def song_index(sess, name):
    """The song's index in the cartridge, from the header of the
    `musicdata.inc` it was built with: `; Songs: a, b, …`, in the order of
    `Songs`."""
    with open(os.path.join(sess.cartridge.directory, "musicdata.inc")) as f:
        for line in f:
            if line.startswith("; Songs: "):
                names = line[len("; Songs: "):].strip().split(", ")
                break
        else:
            raise AssertionError("no song list in musicdata.inc")
    assert name in names, (
        "the cartridge does not carry %s: no page or map asks for it" % name)
    return names.index(name)


def _rom(sess):
    with open(sess.cartridge.rom, "rb") as f:
        return f.read()


def in_the_rom(address):
    """A long cartridge address's offset in the `.sfc`: ExHiROM's mapping
    —`file_offset`, in the cartridge library's `banks.rs`—, the first 4 MB
    at `$C0-$FF`, with their high halves also at `$80-$BF`, and the second
    ones at `$40-$7D`, with theirs at `$00-$3F`."""
    bank, inside = address >> 16, address & 0xFFFF
    if bank >= 0xC0:
        return (bank - 0xC0) << 16 | inside
    if bank >= 0x80:
        assert inside >= 0x8000, hex(address)
        return (bank - 0x80) << 16 | inside
    if bank >= 0x40:
        assert bank < 0x7E, hex(address)
        return 0x400000 | (bank - 0x40) << 16 | inside
    assert inside >= 0x8000, hex(address)
    return 0x400000 | bank << 16 | inside


def song_samples(sess, index):
    """The samples the song's stream names, from `song_samples` in the
    cartridge, the table `song_ensure` looks at: two-byte offsets per song,
    `SONG_TOTAL` of them, and behind them a list each closed with $FF."""
    rom = _rom(sess)
    assert 0 <= index < sess.symbol("SONG_TOTAL"), index
    base = in_the_rom(sess.symbol("song_samples"))
    at = base + (rom[base + 2 * index] | rom[base + 2 * index + 1] << 8)
    samples = []
    while rom[at] != 0xFF:
        samples.append(rom[at])
        at += 1
    assert samples, "song %d names no sample: the table was misread" % index
    return samples


def package_lists(sess, index):
    """Audio package `index` —a map's, in the order of the map table—, from
    `packages` in the cartridge, which `package_load_done` walks: four
    lists closed with $FF, the songs, the effects, the exit songs and the
    separate songs."""
    rom = _rom(sess)
    base = in_the_rom(sess.symbol("packages"))
    at = base + (rom[base + 2 * index] | rom[base + 2 * index + 1] << 8)
    parts = []
    for _ in range(4):
        part = []
        while rom[at] != 0xFF:
            part.append(rom[at])
            at += 1
        parts.append(part)
        at += 1
    return tuple(parts)


def package_samples(sess, index):
    """(the songs, the samples of the effects) of package `index`; the
    effects as `EFFECT` plus their number, as `places_in_aram` gives
    them."""
    songs, effects = package_lists(sess, index)[:2]
    return songs, [EFFECT + e for e in effects]


def places_in_aram(sess, uploaded=False):
    """{sample: its ARAM address} for what the ROM says is in ARAM, from
    `FAR_ARAM_OF` —zero is not there—; an effect's shared place as `EFFECT`
    plus the effect `FAR_EFFECT_IN` notes there. With `uploaded`, without
    what a teleport's package placed and left waiting —3 in `FAR_WANTS`,
    see `upload_placed`—, which has an address and is not up yet."""
    n = sess.symbol("SAMPLES_N")
    first = sess.symbol("SE_FIRST")
    raw = sess.console.ram(sess._ram("FAR_ARAM_OF"), 2 * n)
    wants = sess.console.ram(sess._ram("FAR_WANTS"), n)
    noted = sess.console.ram(sess._ram("FAR_EFFECT_IN"),
                             max(1, sess.symbol("SE_PLACES")))
    places = {}
    for i in range(n):
        where = raw[2 * i] | raw[2 * i + 1] << 8
        if uploaded and wants[i] == 3:
            continue
        if where:
            places[i if i < first else EFFECT + noted[i - first]] = where
    return places


def samples_in_aram(sess):
    return set(places_in_aram(sess))


def playing(sess):
    """The song that plays, or None: `song_current`, unless `music_off`."""
    return None if sess.byte("music_off") else sess.word("song_current")


def stream_start(sess, index):
    """Where the song's stream starts, from the cartridge's `song_lo`,
    `song_hi` and `song_bk`: what `music` is until its first frame runs."""
    rom = _rom(sess)
    low, high, bank = (rom[in_the_rom(sess.symbol(table)) + index]
                       for table in ("song_lo", "song_hi", "song_bk"))
    return bank << 16 | high << 8 | low


def stream_advance(sess):
    """Where the playing stream is, as an address: `music`, or inside an
    `OP_REPEAT` where it returns to, `MUS_BACK_TO`. So it only goes down if
    the song starts over."""
    if sess.byte("MUS_LEFT"):
        low, high, bank = sess.console.ram(sess._ram("MUS_BACK_TO"), 3)
    else:
        low, high, bank = sess.console.ram(sess._ram("music"), 3)
    return bank << 16 | high << 8 | low


def level(sess):
    """`BGM_NOW`: the volume as a gain, in 128ths —(volume/100)² × 128, see
    `Level` in rm2k-snes-bytecode—, the balance and the tempo's step, 50 and
    256 as written.
    See `runtime/bgm_level.s`."""
    raw = sess.console.ram(sess._ram("BGM_NOW"), 4)
    return raw[0], raw[1], raw[2] | raw[3] << 8


def until_it_plays(sess, name, limit=300):
    """Ticks until the song `name` plays, and its index."""
    song = song_index(sess, name)
    sess.until("%s playing" % name, lambda: playing(sess) == song, limit)
    return song
