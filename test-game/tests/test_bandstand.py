"""The bandstand, map 41: a map's song, and a `PlayBGM` at a volume, a
tempo and a fade-in.

The bandstand plays its own theme, `Estro4-2`, at 80 in its properties;
the lawn to its west plays the same, the shed to its east leaves the music
to an event —`music_type` 1— and the hall to its north plays a third,
`Estro5-1`, at 70. On the bandstand the fiddler plays
`Rv540-1` at half volume, faster, softer after a while or fading in, the
singer asks for it twice, and the ledger saves. The guide's "Bandstand"
lands below the ledger's row.

**None of it changes a pixel**, so the RAM is asked: what plays, at which
level, where its stream is, and whether its samples are in ARAM —see
`audio.py`—. The tests' console does not let the core see MSU-1 tracks
—`retro.Console` hands it the ROM alone—, so this is the SPC700's path;
the same singer and fiddler with the tracks are `test_msu_tracks.py`'s.

Until 2026-11-29 these were A Blurred Line's `test_map_song.py`,
`test_song_already_playing.py` and `test_volume_and_tempo.py`, in the
ports, on its Rat Tracks, its Farmland Sheds and its map 3.
"""

import pytest

from rm2k_snes_harness import core_name

import audio
from play import boot, choose, go_to, load

BANDSTAND, LAWN, SHED, HALL = 41, 42, 44, 45
OWN, MUSICIANS, THE_HALLS = "Estro4-2", "Rv540-1", "Estro5-1"
# Where the guide leaves the hero.
ARRIVAL = (10, 12 - 2)
# The gain of each side at 80 and at 70, in 128ths: (v/100)² × 128.
AT_80, AT_70 = 82, 63
# How long it stays before moving on: long enough for the stream to be
# further on than it would be if it restarted on the black frame of the
# next fade.
STAY = 300


def at_the_bandstand(core):
    sess = boot(core)
    go_to(sess, "Bandstand")
    sess.until_control()
    assert sess.map_() == BANDSTAND and sess.cell() == ARRIVAL, (
        "the guide left the hero on map %d, at %s" % (sess.map_(), sess.cell()))
    return sess


def walk(sess, direction, cells, limit=60):
    """`cells` steps `direction`, one at a time: the hero's cell has to
    change on each. Returns as soon as the map changes —a door—."""
    start = sess.map_()
    for _ in range(cells):
        before = sess.cell()
        for _ in range(limit):
            sess.advance(direction)
            if sess.map_() != start:
                return
            if sess.cell() != before:
                break
        else:
            raise AssertionError("the hero did not step %s from %s"
                                 % (direction, before))
    # The cell changes as the step starts: the last one is let finish, or
    # a walk after it reads the hero as stopped.
    sess.run(16)


def through_the_door(sess, direction):
    """Walks `direction` until the map changes, and until the player has
    control on the other side."""
    start = sess.map_()
    walk(sess, direction, 20)
    assert sess.map_() != start, "walking %s found no door" % direction
    sess.until_control()


def talk(sess, direction):
    """Walks `direction` until something stops the hero, and presses A on
    it until its page starts."""
    sess.walk_until_blocked(direction)
    for _ in range(6):
        sess.press("a")
        if sess.running_a_page():
            return
    raise AssertionError("pressing A %s of %s started nothing"
                         % (direction, sess.cell()))


def to_the_fiddler(sess, option):
    """Up to the musicians' row and left to the fiddler, and option
    `option` of their choice."""
    walk(sess, "up", 3)
    talk(sess, "left")
    choose(sess, option)


HALF_VOLUME, FASTER, SOFTER, FADE_IN = range(4)


# --- the map's song ----------------------------------------------------------


@pytest.fixture
def bandstand(core):
    return at_the_bandstand(core)


def test_entering_the_bandstand_plays_its_song(bandstand):
    """The guide's `Teleport` from the meadow, which plays nothing, changes
    the song, and the song arrives with its samples. It is easyrpg's
    `Game_Map::PlayBgm`, which runs on every teleport that changes map:
    without it, a map is entered with the previous one's song."""
    sess = bandstand
    song = audio.song_index(sess, OWN)
    assert audio.playing(sess) == song, (
        "the bandstand was entered and song %s plays; its own is %s, number %d"
        % (audio.playing(sess), OWN, song))
    missing = sorted(set(audio.song_samples(sess, song))
                     - audio.samples_in_aram(sess))
    assert not missing, (
        "the map's song plays and ARAM lacks its samples %s: the converter did "
        "not put it in the bandstand's package" % missing)


def test_a_maps_song_plays_at_the_volume_of_its_properties(bandstand):
    """The bandstand asks for 80, and `Game_Map::PlayBgm` plays it so."""
    assert audio.level(bandstand) == (AT_80, AT_80, 256)


def test_going_to_another_map_with_the_same_song_does_not_restart_it(bandstand):
    """To the lawn, which carries the same: `Game_System::BgmPlay` with the
    name that is already playing goes on from where it was. Restarted, the
    stream would be back near its start, before where it was."""
    sess = bandstand
    sess.run(STAY)
    before = audio.stream_advance(sess)
    through_the_door(sess, "left")
    assert sess.map_() == LAWN
    assert audio.playing(sess) == audio.song_index(sess, OWN)
    after = audio.stream_advance(sess)
    assert after > before, (
        "from the bandstand to the lawn the stream went back from $%06X to "
        "$%06X: the song restarted, and in RM2k it goes on" % (before, after))


def test_a_map_that_leaves_it_to_an_event_does_not_change_what_plays(bandstand):
    """To the shed, `music_type` 1: the bandstand's song goes on."""
    sess = bandstand
    sess.run(STAY)
    before = audio.stream_advance(sess)
    through_the_door(sess, "right")
    assert sess.map_() == SHED
    assert audio.playing(sess) == audio.song_index(sess, OWN), (
        "the shed carries no song of its own and the music changed, or went "
        "silent, on entering")
    assert audio.stream_advance(sess) > before, (
        "the shed carries no song of its own and the one playing restarted")


def test_a_map_with_another_song_starts_it_at_its_own_volume(bandstand):
    """To the hall, which plays its own theme at 70."""
    sess = bandstand
    through_the_door(sess, "up")
    assert sess.map_() == HALL
    assert audio.playing(sess) == audio.song_index(sess, THE_HALLS)
    assert audio.level(sess) == (AT_70, AT_70, 256)


def test_the_level_travels_in_the_saved_game(core, request):
    """`BGM_NOW` goes in `save_table`: a game saved on the bandstand comes
    back at 80, as RM2k's `current_music`, and not as written."""
    if core_name(core) == "bsnes":
        # Not `strict`: whether `irq_music` lands in the gap is timing, so a
        # change elsewhere can make this pass with the bug still there. The
        # mark goes with the fix.
        request.applymarker(pytest.mark.xfail(
            strict=False, raises=AssertionError, reason=(
                "the load hangs: `irq_music` runs the title's finished "
                "stream before the save's song starts. The draft "
                "`loading-a-save-can-hang-in-the-title-s-finished-song`, in "
                "the-advocate-work")))
    sess = at_the_bandstand(core)
    try:
        # The ledger's `OpenSaveMenu` opens a screen with no ticks inside, so
        # A is pressed in frames: a press that waited for a tick would wait
        # for ever.
        sess.walk_until_blocked("down")
        for _ in range(6):
            sess.choose("a")
            if sess.byte("menu_open"):
                break
        sess.screen_up()
        sess.choose()
        load(sess, 0)
        assert sess.map_() == BANDSTAND
        assert audio.playing(sess) == audio.song_index(sess, OWN)
        assert audio.level(sess) == (AT_80, AT_80, 256)
    finally:
        sess.console.write_sram(0, bytes(len(sess.console.sram())))


# --- the musicians -----------------------------------------------------------


def test_asking_twice_for_the_same_song_does_not_restart_it(bandstand):
    """The singer: two `PlayBGM` of the musicians' theme on the same page,
    thirty ticks apart; the second does not start it over —easyrpg's
    `Game_System::BgmPlay` with the same name, which only adjusts the
    level—. Where the stream is, `stream_advance`, goes back to the start
    if it restarts."""
    sess = bandstand
    walk(sess, "up", 3)
    talk(sess, "right")
    song = audio.until_it_plays(sess, MUSICIANS)
    before = audio.stream_advance(sess)
    for _ in range(300):
        sess.run(1)
        now = audio.stream_advance(sess)
        assert now >= before, (
            "the stream went back from $%06X to $%06X: the second `PlayBGM` "
            "restarted the song" % (before, now))
        before = now
    assert not sess.running_a_page(), "the singer's page did not reach its end"
    assert audio.playing(sess) == song


# What the ROM asks of the DSP is in the log of `dsp_music`, `MUS_LOG`: the
# volume is the last value of each `VOL` against what the stream wanted to
# write, `MUS_SHADOW`; the tempo, how many music frames run per video frame,
# which are the log's marks. Without MSU-1 there is no other way to tell:
# not a pixel changes, and there is no audio to compare against anything.

FRAMES = 120


def _turn_on_the_log(sess):
    sess.console.write_ram(sess._ram("MUS_LOG_I"), [0, 0])
    sess.console.write_ram(sess._ram("MUS_LOG_ON"), [1])
    return 0


def _read_the_log(sess, since):
    """The (register, value) pairs that reached `dsp_music` since `since`,
    and where it was left: a ring, read every frame."""
    length = sess.symbol("MUS_LOG_LENGTH")
    until = sess.word("MUS_LOG_I")
    raw = sess.console.ram(sess._ram("MUS_LOG"), length)
    pairs, j = [], since
    while j != until:
        pairs.append((raw[j], raw[j + 1]))
        j = (j + 2) % length
    return pairs, until


def _signed(v):
    return v - 256 if v >= 128 else v


def _volumes(sess, pairs, last):
    """The last value the ROM sent to each `VOL_L` and `VOL_R` of the
    music's voices."""
    mark = sess.symbol("MUS_LOG_MARK")
    for register, value in pairs:
        if register != mark and register < 0x80 and register & 0x0E == 0:
            last[register] = value
    return last


def _compare_with_the_stream(sess, last, factor):
    """Each `VOL` the DSP has against what the stream wrote to it, times
    `factor`/256: `volume_fade`'s arithmetic, the PPU's signed
    multiplier."""
    shadow = sess.console.ram(sess._ram("MUS_SHADOW"), 0x80)
    views = sess.byte("MUS_VIEWS")
    measured = 0
    for register, value in sorted(last.items()):
        if not views & (1 << (register >> 4)):
            continue
        wants = (_signed(shadow[register]) * factor) >> 8
        assert _signed(value) == wants, (
            "register $%02X was left at %d and the stream wrote %d to it: at "
            "%d/256 it had to be left at %d"
            % (register, _signed(value), _signed(shadow[register]), factor,
               wants))
        if abs(_signed(shadow[register])) >= 8:
            measured += 1
    assert measured >= 2, (
        "only %d voices with a noticeable volume: the test cannot tell one "
        "volume from another" % measured)


def test_a_song_at_volume_50_sounds_at_a_quarter(bandstand):
    """The fiddler's "Half volume", a `PlayBGM` at 50: each voice at a
    quarter of what the stream writes to it, 64 of 256 —the stream already
    brings CC7 squared—."""
    sess = bandstand
    to_the_fiddler(sess, HALF_VOLUME)
    audio.until_it_plays(sess, MUSICIANS)
    j = _turn_on_the_log(sess)
    last = {}
    for _ in range(FRAMES):
        sess.run(1)
        pairs, j = _read_the_log(sess, j)
        _volumes(sess, pairs, last)
    _compare_with_the_stream(sess, last, 64)


def test_a_song_at_tempo_150_runs_one_and_a_half_frames_per_frame(bandstand):
    """The fiddler's "Faster", at tempo 150: in 120 video frames, 180 music
    frames, one mark `music_frame` leaves in the log each. The tempo speeds
    the stream up without changing the pitch, as it does a MIDI."""
    sess = bandstand
    to_the_fiddler(sess, FASTER)
    audio.until_it_plays(sess, MUSICIANS)
    mark = sess.symbol("MUS_LOG_MARK")
    j = _turn_on_the_log(sess)
    music_frames = 0
    # Video frames, not ticks: a tick that lasts two frames —a lag frame,
    # which a change in what else the cartridge carries can bring— runs
    # three music frames, and 120 ticks were then 182. The log is read on
    # every frame all the same.
    for _ in range(FRAMES):
        sess.console.run(1)
        pairs, j = _read_the_log(sess, j)
        music_frames += sum(1 for r, _ in pairs if r == mark)
    assert abs(music_frames - FRAMES * 3 // 2) <= 1, (
        "in %d video frames %d music frames ran: at tempo 150 they had to be "
        "%d" % (FRAMES, music_frames, FRAMES * 3 // 2))


def test_the_same_song_at_another_volume_lowers_without_restarting(bandstand):
    """The fiddler's "Softer": at 100 and, thirty ticks later, at 50. The
    song goes on where it was and the voices already sounding drop to a
    quarter without waiting for the next note."""
    sess = bandstand
    to_the_fiddler(sess, SOFTER)
    audio.until_it_plays(sess, MUSICIANS)
    j = _turn_on_the_log(sess)
    last = {}
    before = audio.stream_advance(sess)
    for _ in range(300):
        sess.run(1)
        pairs, j = _read_the_log(sess, j)
        _volumes(sess, pairs, last)
        now = audio.stream_advance(sess)
        assert now >= before, (
            "the stream went back from $%06X to $%06X: the `PlayBGM` at "
            "another volume restarted the song" % (before, now))
        before = now
        if not sess.running_a_page():
            break
    assert not sess.running_a_page(), "the fiddler's page did not reach its end"
    _compare_with_the_stream(sess, last, 64)


def test_a_song_that_fades_in_starts_silent_and_reaches_its_volume(bandstand):
    """The fiddler's "Fade in", two seconds: the level goes up from zero
    —`bgm_fade` at 2, see `bgm_fade_in_start`— and each voice is the
    stream's times the fade's factor, `FADE_N`. Halfway, about half as
    loud; past the two seconds, the stream's. By hardware frames, which are
    what the fade counts."""
    sess = bandstand
    to_the_fiddler(sess, FADE_IN)
    audio.until_it_plays(sess, MUSICIANS)
    assert sess.byte("bgm_fade") == 2, (
        "the song started and no fade-in is running: `bgm_fade` is %d"
        % sess.byte("bgm_fade"))
    j = _turn_on_the_log(sess)
    last = {}
    factor = None
    for _ in range(60):
        sess.console.run(1)
        pairs, j = _read_the_log(sess, j)
        _volumes(sess, pairs, last)
        factor = sess.word("FADE_N")
    assert 96 <= factor <= 160, (
        "a second into a fade-in of two the factor is %d of 256" % factor)
    _compare_with_the_stream(sess, last, factor)
    for _ in range(90):
        sess.console.run(1)
        pairs, j = _read_the_log(sess, j)
        _volumes(sess, pairs, last)
    assert sess.byte("bgm_fade") == 0, "two and a half seconds and it still fades"
    _compare_with_the_stream(sess, last, 256)
