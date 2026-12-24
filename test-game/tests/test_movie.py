"""`PlayMovie`, from the MSU-1: the tester's `movie` plays
`Movie/Countdown.avi` —`movie_clip.py` says what is in it— with the
musicians' theme playing, and `movie-after-a-fade` after fading it out and
erasing the screen, as a game's page does around its movie.

The pictures come from the `.msu`, through the MSU-1's data port, and the
sound is a track: `runtime/movie.s`, and `rm2k-snes-movies` for what the
converter makes of the file. So these run on `release` with its `.msu` and
its tracks beside it, `msu_card.py`, and one without, where the page has to
go on as if the movie had ended at once.

**Every field of the movie is looked at**, at the console's 15 bits,
against the pictures the `.msu` carries, decoded here by the format's rule:
each field shows one whole picture, never a mix of two, each picture for
the fields the project says, in order and none missing. **And the sound is
listened to**: the movie flashes when it beeps, and the frame the flash
appears in is compared with the frame the beep starts in.

What no emulator does is fall behind: the FX Pak serves the port from a
buffer it refills from its card. A wrong number in front of a row of tiles
is how the console knows, so a `.msu` with one damaged is how the test gets
there, and what it then asks is what a player would: the pictures that
could not be shown in time are skipped, and the ones after are on the
screen when they would have been.

In snes9x and in bsnes.
"""

import os
import tomllib
from array import array

import numpy

import audio
import movie_clip
from msu_card import ROOT, card, far, msu_entries, release_msu, signed_msu
from play import boot, run_case
from rm2k_snes_harness import golden

SONG = "Rv540-1"
# The console's screen, and a tile.
SCREEN = (256, 224)
TILE = 8
PALETTE = 512
MAPS = 2 * 0x800
# `MV_STATE`'s values, in `runtime/movie.s`.
PLAYING, DONE, NO_MSU = 1, 2, 3
# Below this a peak is rounding noise, not a beep.
AUDIBLE = 1000

with open(os.path.join(ROOT, "advocate.toml"), "rb") as f:
    MOVIE = tomllib.load(f)["movie"]
WIDTH, HEIGHT, FIELDS = MOVIE["width"], MOVIE["height"], MOVIE["fields"]
COLUMNS, ROWS = WIDTH // TILE, HEIGHT // TILE
ROW_BYTES = COLUMNS * TILE * TILE
# A picture in the stream: each row of tiles and the palette behind the two
# bytes of its number.
PICTURE_BYTES = ROWS * (2 + ROW_BYTES) + 2 + PALETTE
LEFT, TOP = (SCREEN[0] - WIDTH) // 2, (SCREEN[1] - HEIGHT) // 2


def movie_entry(msu):
    """Where the movie's entry is in `msu`, and its bytes: the last one."""
    index, entries = msu_entries(msu)
    return index[-1][0], entries[-1]


def decoded(picture):
    """A picture of the stream as the screen shows it: `SCREEN`'s lines of
    15-bit colours, black around it."""
    rows = numpy.frombuffer(picture[:ROWS * (2 + ROW_BYTES)], numpy.uint8)
    rows = rows.reshape(ROWS, 2 + ROW_BYTES)[:, 2:]
    tiles = rows.reshape(ROWS, COLUMNS, 4, TILE, 2)
    # Eight planes, two a block of sixteen bytes, a byte of each a line; the
    # pixel on the left is the high bit.
    bits = numpy.unpackbits(tiles, axis=-1).reshape(ROWS, COLUMNS, 4, TILE, 2, TILE)
    index = numpy.zeros((ROWS, COLUMNS, TILE, TILE), numpy.uint16)
    for block in range(4):
        for half in range(2):
            index |= bits[:, :, block, :, half, :].astype(numpy.uint16) << (2 * block + half)
    index = index.transpose(0, 2, 1, 3).reshape(HEIGHT, WIDTH)
    words = numpy.frombuffer(picture[-PALETTE:], "<u2")
    colours = numpy.stack([words & 31, words >> 5 & 31, words >> 10 & 31],
                          axis=-1).astype(numpy.uint8)
    screen = numpy.zeros((SCREEN[1], SCREEN[0], 3), numpy.uint8)
    screen[TOP:TOP + HEIGHT, LEFT:LEFT + WIDTH] = colours[index]
    return screen


def pictures_of(msu):
    """Every picture of the movie in `msu`, decoded, and the numbers each
    carries, in order."""
    _, entry = movie_entry(msu)
    body = entry[MAPS:]
    assert len(body) % PICTURE_BYTES == 0, "the movie's entry is not whole pictures"
    out, numbers = [], []
    for at in range(0, len(body), PICTURE_BYTES):
        picture = body[at:at + PICTURE_BYTES]
        out.append(decoded(picture))
        numbers += [int.from_bytes(picture[k * (2 + ROW_BYTES):][:2], "big")
                    for k in range(ROWS + 1)]
    return out, numbers


def seen(sess):
    """The screen at 15 bits, as `decoded` gives a picture."""
    return numpy.asarray(sess.image().convert("RGB")) >> 3


def watch(sess, limit=1200):
    """Plays frames until the movie the tester just started is over, and
    gives back, per frame of it: the screen, and how much sound the core
    had given when the frame began."""
    for _ in range(limit):
        if far(sess, "MV_STATE")[0] == PLAYING:
            break
        sess.console.run(1)
    else:
        raise AssertionError("the movie did not start in %d frames" % limit)
    frames = []
    while far(sess, "MV_STATE")[0] == PLAYING:
        assert len(frames) < limit, "the movie did not end in %d frames" % limit
        before = len(sess.console.audio)
        sess.console.run(1)
        frames.append((seen(sess), before))
    assert far(sess, "MV_STATE")[0] == DONE
    return frames


def which(screen, pictures, around):
    """Which picture `screen` is, of the ones around `around`; None if it is
    black, and an error if it is anything else: half of two, a row of
    another."""
    if not screen.any():
        return None
    for k in range(max(around - 8, 0), min(around + 8, len(pictures))):
        if numpy.array_equal(screen, pictures[k]):
            return k
    raise AssertionError("a frame of the movie shows no picture of it, whole, "
                         "around picture %d" % around)


def shown(frames, pictures):
    """Which picture each frame shows, or None before the first."""
    out, last = [], 0
    for screen, _ in frames:
        k = which(screen, pictures, last)
        out.append(k)
        last = k if k is not None else last
    return out


def stat(sess, name):
    return int.from_bytes(far(sess, name, 2), "little")


def started(core, case, **options):
    """The tester's case chosen, with `MV_STATE` at zero first: it says what
    the last movie did, and nothing clears it at boot, so before the first
    one it is whatever the RAM came with."""
    sess = boot(core, **options)
    sess.put_byte("MV_STATE", 0)
    run_case(sess, case, True)
    return sess


def with_the_card(tmp_path, core, case, msu=None):
    sess = started(core, case, rom=card(tmp_path / "card", msu), msu=True)
    assert far(sess, "MSU_HAS")[0], (
        "MSU-1 did not turn on: this test measures nothing")
    return sess


def test_what_the_converter_made_is_the_movie_at_the_consoles_rate():
    """The `.msu`'s pictures are the file's, one for each two fields of the
    console's 60.0988 a second: four seconds are 120 of them, the number
    each says is its own or the one before —the file runs at 30, a hair
    slower—, and the rows and palettes are counted from zero."""
    pictures, numbers = pictures_of(release_msu())
    rate = 21477272 / (1364 * 262 - 2) / FIELDS
    assert abs(len(pictures) - movie_clip.PICTURES / movie_clip.RATE * rate) < 1
    assert numbers == [n & 0xFFFF for n in range(len(numbers))]
    from PIL import Image
    for k, picture in enumerate(pictures):
        image = Image.fromarray(picture << 3)
        number, flash = movie_clip.read_number(image, LEFT, TOP, WIDTH, HEIGHT)
        assert number in (k, k - 1), "picture %d says it is %d" % (k, number)
        assert flash == movie_clip.flashes(number), "picture %d's flash" % k


def test_every_field_is_a_whole_picture_in_its_turn(tmp_path, core):
    pictures, _ = pictures_of(release_msu())
    sess = with_the_card(tmp_path, core, "movie")
    frames = watch(sess)
    order = shown(frames, pictures)
    first = next(i for i, k in enumerate(order) if k is not None)
    assert order[first] == 0, "the first picture shown"
    for i in range(first, len(order)):
        assert order[i] == (i - first) // FIELDS, (
            "frame %d of the movie shows picture %s" % (i, order[i]))
    # The last one stays its fields too, and then the screen goes.
    assert len(order) - first in (FIELDS * len(pictures),
                                  FIELDS * len(pictures) + 1)
    assert stat(sess, "MV_SHOWN") == len(pictures)
    assert stat(sess, "MV_SKIPPED") == 0
    assert stat(sess, "MV_BAD") == 0
    # The part that took longest to go up left the screen on before the
    # picture's first line: the lines it took, of the ones without picture.
    assert 0 < stat(sess, "MV_USED") < stat(sess, "MV_BLACK"), (
        "a part of a picture took %d lines to go up, and a field has %d "
        "without picture" % (stat(sess, "MV_USED"), stat(sess, "MV_BLACK")))


def beeps(sess, frames):
    """The frame each beep starts in, by the sound the core gave: where it
    goes from silence to something, a tenth of a second apart at least."""
    start = frames[0][1]
    sound = numpy.abs(numpy.frombuffer(
        bytes(sess.console.audio[start:]), "<i2").astype(numpy.int32))
    sound = sound.reshape(-1, 2).max(axis=1)
    loud = numpy.flatnonzero(sound > AUDIBLE)
    gap = int(sess.console.sample_rate()) // 10
    onsets = [loud[0]] + [b for a, b in zip(loud, loud[1:]) if b - a > gap]
    bounds = [(before - start) // 4 for _, before in frames]
    return [int(numpy.searchsorted(bounds, onset, side="right")) - 1
            for onset in onsets]


def test_the_sound_goes_with_the_pictures(tmp_path, core):
    """Each of the movie's four beeps starts in the frame its flash appears
    in, or the one before or after: a picture lasts two, and the core hands
    the sound over in pieces."""
    pictures, _ = pictures_of(release_msu())
    sess = with_the_card(tmp_path, core, "movie")
    frames = watch(sess)
    order = shown(frames, pictures)
    from PIL import Image
    flashing = [k is not None and movie_clip.read_number(
        Image.fromarray(screen << 3), LEFT, TOP, WIDTH, HEIGHT)[1]
        for (screen, _), k in zip(frames, order)]
    flashes = [i for i in range(1, len(flashing))
               if flashing[i] and not flashing[i - 1]]
    heard = beeps(sess, frames)
    assert len(flashes) == len(heard) == movie_clip.PICTURES // movie_clip.FLASH_EVERY, (
        "flashes at frames %s and beeps at %s" % (flashes, heard))
    apart = [h - f for f, h in zip(flashes, heard)]
    assert all(abs(d) <= 1 for d in apart), (
        "the beeps start %s frames after their flashes" % apart)
    # And nothing of it is heard once it is over.
    sess.until_control()
    quiet = len(sess.console.audio)
    sess.run(30)
    after = numpy.frombuffer(bytes(sess.console.audio[quiet:]), "<i2")
    assert far(sess, "MSU_PLAYING")[0], "the song did not come back"
    assert numpy.abs(after.astype(numpy.int32)).max() > AUDIBLE


def test_the_map_and_its_song_come_back(tmp_path, core):
    sess = with_the_card(tmp_path, core, "movie")
    song = audio.song_index(sess, SONG)
    watch(sess)
    sess.until_control()
    assert sess.word("song_current") == song
    assert far(sess, "MSU_PLAYING")[0], "the song's track is not playing"
    sess.run(2)
    golden("movie-back", sess.image(), core)


def test_after_a_fade_the_movie_plays_and_the_silence_stays(tmp_path, core):
    """With the screen erased and the song faded out, as a page leaves them
    before its movie: the pictures are seen all the same, the song is not
    started again, and the map shows when the page shows it."""
    pictures, _ = pictures_of(release_msu())
    sess = with_the_card(tmp_path, core, "movie-after-a-fade")
    song = audio.song_index(sess, SONG)
    order = shown(watch(sess), pictures)
    assert sum(k is not None for k in order) >= FIELDS * len(pictures)
    assert stat(sess, "MV_SKIPPED") == 0
    sess.until_control()
    assert not far(sess, "MSU_PLAYING")[0], "a song started after the movie"
    assert sess.byte("music_off")
    # The song a fade cut is still the one a battle would give back.
    assert sess.word("song_current") == song
    sess.run(2)
    golden("movie-back", sess.image(), core)


def test_a_damaged_row_is_skipped_over_and_the_rest_is_on_time(tmp_path, core):
    """A row of picture 40 with another number in front: that picture is
    shown —its tiles are right—, the ones that cannot be shown in time
    after the seek are not, and from then on each picture is on the screen
    in the fields it would have been."""
    msu = bytearray(release_msu())
    where, _ = movie_entry(msu)
    damaged = 40
    at = where + MAPS + damaged * PICTURE_BYTES + 3 * (2 + ROW_BYTES)
    msu[at] ^= 0x55
    pictures, _ = pictures_of(release_msu())
    # Not signed again: the ROM knows a `.msu` by the signature it carries,
    # which is still its own. A card that falls behind looks like this.
    sess = with_the_card(tmp_path, core, "movie", bytes(msu))
    order = shown(watch(sess), pictures)
    first = next(i for i, k in enumerate(order) if k is not None)
    assert stat(sess, "MV_BAD") == 1
    skipped = stat(sess, "MV_SKIPPED")
    assert 0 < skipped < 8, "%d pictures skipped" % skipped
    assert stat(sess, "MV_SHOWN") == len(pictures) - skipped
    missing = set(range(len(pictures))) - set(order)
    assert missing == set(range(damaged + 1, damaged + 1 + skipped)), (
        "the pictures never shown: %s" % sorted(missing))
    for i in range(first, len(order)):
        due = (i - first) // FIELDS
        assert order[i] == (damaged if due in missing else due), (
            "frame %d of the movie shows picture %s" % (i, order[i]))


def test_without_the_msu_the_page_goes_on(core):
    """No MSU-1: nothing is played, nothing is touched, and the page goes
    on with its song playing."""
    sess = started(core, "movie")
    song = audio.song_index(sess, SONG)
    sess.until("the song playing", lambda: audio.playing(sess) == song, 120)
    sess.until_control()
    assert far(sess, "MV_STATE")[0] == NO_MSU
    assert audio.playing(sess) == song
    sess.run(2)
    golden("movie-back", sess.image(), core)


def test_another_builds_msu_plays_nothing(tmp_path, core):
    """A `.msu` that is not this cartridge's —a byte of the movie changed,
    and signed as the build would—: as without the MSU-1."""
    msu = bytearray(release_msu())
    where, _ = movie_entry(msu)
    msu[where + MAPS + 100] ^= 0xFF
    sess = started(core, "movie",
                   rom=card(tmp_path / "card", signed_msu(bytes(msu))), msu=True)
    sess.until_control()
    assert far(sess, "MV_STATE")[0] == NO_MSU
