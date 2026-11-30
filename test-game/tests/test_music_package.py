"""That the song the ROM says it plays has its samples in ARAM, and how a
map's audio package goes up when it does not fit beside what plays.

**Silence does not change a pixel**: a song that plays against a directory
of silences goes past every golden. So what is asked is what `song_ensure`
looks at in runtime/audio_package.s: for each sample the song's stream
names —`song_samples`, from the cartridge—, that `FAR_ARAM_OF` says where
it is. One that is not there points to the silence block: a note that is
not heard.

The bandstand's rooms are made for it, with three themes whose samples no
two share —see `test_bandstand.py` and `AUTHORS.md`—: the bandstand's
own, `Estro4-2` (strings), the musicians', `Rv540-1` (piano), and the
hall's, `Estro5-1` (harpsichord and guitar). The bandstand's package
carries the first two, which together fill the ARAM: every sample is
limited by its worst package, so each package with both is full, and
anything beside them does not fit. Each case asks first that it does not
fit, or it would pass without exercising anything.

Until 2026-11-29 these were A Blurred Line's `test_music_package.py`, in
the ports, on its maps 2, 3, 10 and 38. Two of its cases stay there: the
title's song, until the test game's `release` has a title, and the step
from its map 2 to 3 —a song from outside a package that does not fit even
empty, uploaded into the gaps beside what is up, without moving it—, which
needs the song to land between two sizes the SoundFont decides: see the
task `the-move-music-and-the-msu-pair`, in the-advocate-work.
"""

from rm2k_snes_harness import SNES9X

import audio
from play import boot
from test_bandstand import (BANDSTAND, HALL, LAWN, SHED, at_the_bandstand,
                            talk, through_the_door, walk)

OWN, MUSICIANS, THE_HALLS = "Estro4-2", "Rv540-1", "Estro5-1"


def partial(sess):
    """Whether the package went up incomplete: `PKG_PARTIAL`."""
    return bool(sess.byte("PKG_PARTIAL"))


def package_wants(sess, map_id, *songs):
    """Every sample package `map_id` asks for —its songs' and its effects—
    and `songs`' too."""
    index = sess.cartridge.maps.index(map_id)
    package_songs, effects = audio.package_samples(sess, index)
    wants = set(effects)
    for song in list(package_songs) + list(songs):
        wants |= set(audio.song_samples(sess, song))
    return wants


def at_the_hall(core):
    sess = at_the_bandstand(core)
    through_the_door(sess, "up")
    assert sess.map_() == HALL
    return sess


def test_each_package_fits_whole_even_with_aram_fragmented(core):
    """Jumps between the maps with music, with it silenced before each one:
    the arrival package has to end up whole.

    With nothing playing nothing is pinned, and each package fits on its
    own —the converter makes sure—. What could leave something out is that
    the samples the new package shares with the one before stay where they
    were, and the gaps they leave are not enough for the rest:
    `package_load_done` first decides where each one goes and, if something
    does not fit, lays everything out again from scratch before uploading
    anything. Coming back from a battle, which silences the music before
    loading the map's package, is the same path. The jumps are asked from
    outside —`go_to_map`—: what is tested is the load, in an order no walk
    gives."""
    sess = boot(core)
    failures = []
    for map_ in (41, 45, 42, 44, 41, 1, 45, 41, 44, 42, 45, 1, 41):
        sess.put_byte("music_off", 1)
        sess.go_to_map(map_, 10, 10, ticks=60)
        missing = sorted(package_wants(sess, map_) - audio.samples_in_aram(sess))
        if missing:
            failures.append("map %d: %s" % (map_, missing))
    assert not failures, (
        "packages that arrived incomplete with the music silenced: %s"
        % "; ".join(failures))


def test_the_package_that_did_not_fit_with_another_song_playing_completes(core):
    """Into the shed with the hall's theme playing, and the bandstand's
    `PlayBGM` after it.

    The samples of the song that plays are not moved when the new map's
    package loads —the music goes on through the fade—, so what the package
    brings goes into what is left beside it, and the last of its list, the
    effects, may not fit. The next `PlayBGM` silences that song and is the
    one that completes the package, if it fits with the new song.

    From the hall through its east door: the shed leaves the music to an
    event, so the hall's theme arrives playing, and the bell-ringer plays
    the bandstand's. It asks first that the package arrived incomplete, and
    then that with the new song playing every effect of the shed is
    there."""
    sess = at_the_hall(core)
    hall = audio.song_index(sess, THE_HALLS)
    through_the_door(sess, "right")
    assert sess.map_() == SHED
    assert audio.playing(sess) == hall, "the hall's theme did not arrive playing"
    assert partial(sess), (
        "the shed's package went in whole beside the hall's theme, so the case "
        "does not exercise the completion")
    talk(sess, "right")
    audio.until_it_plays(sess, OWN)
    _songs, effects = audio.package_samples(sess, sess.cartridge.maps.index(SHED))
    missing = sorted(set(effects) - audio.samples_in_aram(sess))
    assert not missing, (
        "with the bandstand's theme playing, the shed's package still lacks "
        "the effects %s of %s: the `PlayBGM` had to complete what did not fit "
        "beside the hall's" % (missing, sorted(effects)))


def test_the_exit_song_uploads_alone(core):
    """The shed's north door plays the hall's theme and leaves: a
    `PlayBGM` followed by a jump, with no effect or branch between, is an
    **exit** one —the compiler decides it, and
    `a_song_is_an_exit_one_only_if_every_playbgm_of_it_is` in
    `rm2k-snes-events` looks at that—, so it does not have to fit with the
    map's effects. If it is not in ARAM it goes up **alone**, and the
    package is marked incomplete, so that the next `PlayBGM` completes it
    if the page did not leave.

    From the bandstand, with its theme playing, into the shed —whose
    package is then whole— and up to the door. It asks first that the exit
    theme did not fit beside the package."""
    sess = at_the_bandstand(core)
    through_the_door(sess, "right")
    assert sess.map_() == SHED
    index = sess.cartridge.maps.index(SHED)
    exits = audio.package_lists(sess, index)[2]
    hall = audio.song_index(sess, THE_HALLS)
    assert exits == [hall], (
        "the shed's exit songs are %s and the hall's theme is %d: the case "
        "looks at nothing" % (exits, hall))
    of_the_package = package_wants(sess, SHED)
    its_own = set(audio.song_samples(sess, hall))
    before = audio.samples_in_aram(sess)
    assert not of_the_package - before, (
        "with the bandstand's theme playing the shed's package lacks %s"
        % sorted(of_the_package - before))
    assert its_own - before, (
        "the exit theme was already whole in ARAM beside the package: the "
        "case does not exercise the upload")
    walk(sess, "up", 9)
    for _ in range(900):
        sess.console.run(1)
        if sess.map_() == SHED and audio.playing(sess) == hall:
            break
    else:
        raise AssertionError("the exit theme did not play in the shed")
    now = audio.samples_in_aram(sess)
    assert not its_own - now, (
        "the exit theme plays without the samples %s" % sorted(its_own - now))
    assert partial(sess), (
        "the exit theme went up alone and the package was not marked "
        "incomplete")


def test_the_separate_song_uploads_with_the_packages_effects(core):
    """The piper, on the lawn: the musicians' theme is apart there —`[music]
    apart_themes` in `advocate.toml`—, so its `PlayBGM` uploads **the song
    with the package's effects**, without the lawn's own theme, and the
    package is left incomplete. With it playing, its samples and the
    lawn's effects —the piper's knock— have to be there; treated as an exit
    one, the effects would be missing. It asks first that the musicians'
    theme did not fit beside the package."""
    sess = at_the_bandstand(core)
    through_the_door(sess, "left")
    assert sess.map_() == LAWN
    index = sess.cartridge.maps.index(LAWN)
    musicians = audio.song_index(sess, MUSICIANS)
    assert audio.package_lists(sess, index)[3] == [musicians], (
        "the musicians' theme is not apart on the lawn: the case looks at "
        "nothing")
    songs, effects = audio.package_samples(sess, index)
    assert musicians not in songs
    of_the_package = set()
    for song in songs:
        of_the_package |= set(audio.song_samples(sess, song))
    its_own = set(audio.song_samples(sess, musicians))
    before = audio.samples_in_aram(sess)
    assert its_own - before, (
        "the musicians' theme was already whole in ARAM beside the package: "
        "the case does not exercise the upload")
    talk(sess, "left")
    audio.until_it_plays(sess, MUSICIANS, 900)
    now = audio.samples_in_aram(sess)
    assert not its_own - now, (
        "the apart theme plays without the samples %s" % sorted(its_own - now))
    assert not set(effects) - now, (
        "with the apart theme playing the lawn's effects %s are missing"
        % sorted(set(effects) - now))
    assert of_the_package - its_own - now, (
        "the lawn's own theme is still whole beside the apart one: it did not "
        "go up alone")
    assert partial(sess), (
        "the apart theme went up without the lawn's and the package was not "
        "marked incomplete")


def test_the_effects_share_directory_places():
    """The effects do not take SPC700 directory entries from the music.

    SRCN is one byte, so the directory reaches 255 entries. Until
    2026-09-26 each effect had its own; since then they share the places
    at the end, `SE_PLACES` —two effects that never go in the same package
    can go in the same place—, and what they free is for the copies. The
    test game has two effects, `Decision2` on the meadow and `Knock` on the
    lawn and the shed, which never meet: one place.

    Read from the cartridge: that the effects take fewer places than there
    are effects, that no package has two effects in the same place —they
    would step on each other in ARAM— and that the places are no more than
    the effects of the most loaded package."""
    from rm2k_snes_harness import cartridge

    release = cartridge()
    s = release.symbols
    with open(release.rom, "rb") as f:
        rom = f.read()
    assert s["SAMPLES_N"] <= 255, s["SAMPLES_N"]
    assert s["SE_PLACES"] < s["EFFECTS_N"], (
        "the %d effects take %d directory places: they do not share"
        % (s["EFFECTS_N"], s["SE_PLACES"]))
    assert s["SAMPLES_N"] == s["SE_FIRST"] + s["SE_PLACES"]
    place = rom[audio.in_the_rom(s["effect_place"]):
                audio.in_the_rom(s["effect_place"]) + s["EFFECTS_N"]]
    base = audio.in_the_rom(s["packages"])
    most_loaded, clashing = 0, []
    for p in range(s["PACKAGES_N"]):
        at = base + (rom[base + 2 * p] | rom[base + 2 * p + 1] << 8)
        while rom[at] != 0xFF:          # the songs
            at += 1
        at += 1
        effects = []
        while rom[at] != 0xFF:
            effects.append(rom[at])
            at += 1
        effects = sorted(set(effects))
        most_loaded = max(most_loaded, len(effects))
        places = [place[e] for e in effects]
        if len(set(places)) < len(places):
            clashing.append("package %d: effects %s in places %s"
                            % (p, effects, places))
    assert not clashing, (
        "effects of the same package in the same directory place: %s"
        % "; ".join(clashing))
    assert s["SE_PLACES"] == most_loaded, (
        "the effects take %d directory places and the most loaded package "
        "brings %d" % (s["SE_PLACES"], most_loaded))


def test_an_effect_does_not_sound_with_anothers_sample(core):
    """A directory place is shared by effects of different packages, and
    `sound_play` does not play an effect if the one noted in its place is
    another.

    It is the case of an effect asked for on a map whose package does not
    bring it —a common event's, which belongs to no map—: its place holds a
    neighbour's sample, and without the question that one would sound. No
    page of the game does it, so it is forced: the shed's bell-ringer
    knocks, with `FAR_EFFECT_IN` changed to the other effect right before.
    The control, without changing it, has to sound."""
    def sounds(change):
        sess = at_the_bandstand(core)
        through_the_door(sess, "right")
        assert sess.map_() == SHED
        if change:
            places = max(1, sess.symbol("SE_PLACES"))
            noted = sess.console.ram(sess._ram("FAR_EFFECT_IN"), places)
            sess.console.write_ram(
                sess._ram("FAR_EFFECT_IN"),
                [(e + 1) % sess.symbol("EFFECTS_N") if e != 0xFF else e
                 for e in noted])
        talk(sess, "right")
        for _ in range(120):
            sess.run(1)
            for voice in ("SE_FRAMES", "SE2_FRAMES"):
                if any(sess.console.ram(sess._ram(voice), 2)):
                    return True
        return False

    assert sounds(False), (
        "the bell-ringer's knock did not sound without touching anything: the "
        "case looks at nothing")
    assert not sounds(True), (
        "with another effect noted in its place, the knock sounded all the "
        "same: `sound_play` does not look at `FAR_EFFECT_IN`")
