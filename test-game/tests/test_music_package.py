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

A fourth theme, the flautist's `Estro6-1` in the shed, is in no package,
and its weight is tuned for one case: see
`test_a_song_that_cannot_fit_with_the_package_goes_into_the_gaps`.

Until 2026-11-29 these were A Blurred Line's `test_music_package.py`, in
the ports, on its maps 2, 3, 10 and 38, and until 2026-11-30 the step from
its map 2 to 3 was too. Its title's cases stay there, until the test
game's `release` has a title.
"""

from rm2k_snes_harness import SNES9X

import audio
from play import boot
from test_bandstand import (BANDSTAND, HALL, LAWN, SHED, at_the_bandstand,
                            talk, through_the_door, walk)

OWN, MUSICIANS, THE_HALLS = "Estro4-2", "Rv540-1", "Estro5-1"
# The flautist's, in the shed, which is in no package: see
# `test_a_song_that_cannot_fit_with_the_package_goes_into_the_gaps`.
THE_FLAUTISTS = "Estro6-1"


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


def sample_bytes(sess, sample):
    """What `sample` weighs in ARAM —a music sample, or an effect as
    `audio.EFFECT` plus its number—, from its row of `sample_table` in the
    cartridge, the length `wanted_fits` adds up: seven bytes a row, the
    length at +3, and an effect's row at `SE_FIRST` plus its number."""
    rom = audio._rom(sess)
    base = audio.in_the_rom(sess.symbol("sample_table"))
    if sample >= audio.EFFECT:
        sample = sess.symbol("SE_FIRST") + sample - audio.EFFECT
    at = base + 7 * sample + 3
    return rom[at] | rom[at + 1] << 8


def gaps(sess, places):
    """The free stretches of the ARAM's data between `places` —{sample:
    address}—, largest first."""
    taken = sorted((at, at + sample_bytes(sess, s)) for s, at in places.items())
    out, at = [], sess.symbol("ARAM_DATA")
    for start, end in taken + [(sess.symbol("ARAM_END"),) * 2]:
        if start > at:
            out.append(start - at)
        at = max(at, end)
    return sorted(out, reverse=True)


# How long, in hardware frames, the silence of the flautist's `PlayBGM` can
# last: one second. A cap and not a measurement: laying the whole ARAM out
# again, as before 2026-09-30, went over eighty in A Blurred Line;
# uploading only the song, it stays well below.
FLUTE_CAP = 60


def test_a_song_that_cannot_fit_with_the_package_goes_into_the_gaps(core):
    """The singer's theme, the musicians', into the shed, and there the
    flautist's `Estro6-1`, which belongs to no package —an automatic common
    event plays it, the flautist only turns its switch on—: its `PlayBGM`
    freezes the picture and silences the music while it uploads the song,
    and it has to upload only what is missing.

    The shed's package arrives incomplete beside the musicians' theme —the
    bandstand's theme goes up whole, and of the effects only the knock—, so
    the `PlayBGM` has to upload the flautist's song with the package behind
    it. But that song, the shed's songs and their effects together do not
    fit in the ARAM in any way —`wanted_fits` says so, and `PKG_COMPACT`
    goes to 2—, so laying it out again from scratch completes nothing: it
    would only upload again elsewhere what was already there, which is what
    `package_load_done` did until 2026-09-30. It asks that what was there
    before the `PlayBGM` and still is has not moved, and that the silence
    does not go over `FLUTE_CAP`.

    **The case depends on the song's weight**, which the SoundFont and the
    converter's rates decide: it has to weigh more than the free ARAM minus
    the shed's songs and effects, or it fits beside them once laid out
    again, and it has to fit, sample by sample, in the gaps the musicians'
    theme leaves beside what of the package is up, or the ROM rightly lays
    it all out again. `Estro6-1` is tuned to land between the two with
    FluidR3_GM —see `AUTHORS.md`—, and out of them the test does not pass:
    it says the case looks at nothing, with the weights, for whoever tunes
    it again.

    Until 2026-11-30 it was A Blurred Line's
    `test_going_from_2_to_3_does_not_upload_what_was_there_again`, on its
    maps 2 and 3, with its `TF3_1_awe`."""
    sess = at_the_bandstand(core)
    musicians = audio.song_index(sess, MUSICIANS)
    flutes = audio.song_index(sess, THE_FLAUTISTS)
    walk(sess, "up", 3)
    talk(sess, "right")
    audio.until_it_plays(sess, MUSICIANS)
    sess.until("the singer's page ends", lambda: not sess.running_a_page(), 600)
    walk(sess, "down", 3)
    through_the_door(sess, "right")
    assert sess.map_() == SHED
    assert audio.playing(sess) == musicians, (
        "the musicians' theme did not arrive playing")
    assert partial(sess), (
        "the shed's package went in whole beside the musicians' theme, so "
        "the `PlayBGM` has nothing to complete and the case looks at nothing")
    talk(sess, "down")
    before = None
    silent = 0
    # One hardware frame at a time and not one tick: frozen, the ROM does
    # not count ticks.
    for _ in range(900):
        sess.console.run(1)
        if sess.byte("music_off"):
            silent += 1
            continue
        if sess.word("song_current") == flutes:
            break
        # The last thing before the `PlayBGM`, with the musicians' theme
        # playing: what is up, not what the package left waiting —that is
        # not uploaded again if it moves, it was never uploaded—.
        before = audio.places_in_aram(sess, uploaded=True)
    else:
        raise AssertionError("the flautist's song did not play")
    assert before is not None, "the musicians' theme did not play in the shed"

    index = sess.cartridge.maps.index(SHED)
    songs, effects = audio.package_samples(sess, index)
    of_the_package = set(effects)
    for song in songs:
        of_the_package |= set(audio.song_samples(sess, song))
    its_own = set(audio.song_samples(sess, flutes))
    assert not its_own & of_the_package, (
        "the flautist's song shares samples with the shed's package: the "
        "weights below do not add up")
    if sess.byte("PKG_COMPACT") != 2:
        free = sess.symbol("ARAM_END") - sess.symbol("ARAM_DATA")
        package = sum(sample_bytes(sess, s) for s in of_the_package)
        stays = {s: at for s, at in before.items()
                 if s not in audio.song_samples(sess, musicians)}
        raise AssertionError(
            "the flautist's song weighs %d bytes, in samples of %s: it has "
            "to weigh more than %d —the free ARAM, %d, minus the shed's "
            "package, %d— and fit in the gaps the musicians' theme leaves, "
            "%s. `PKG_COMPACT` is %d and not 2, so the ROM laid the ARAM out "
            "again and the case looks at nothing: tune `%s` again, see "
            "`AUTHORS.md`"
            % (sum(sample_bytes(sess, s) for s in its_own),
               sorted(sample_bytes(sess, s) for s in its_own), free - package,
               free, package, gaps(sess, stays), sess.byte("PKG_COMPACT"),
               THE_FLAUTISTS))

    were_there = of_the_package & set(before)
    assert were_there, (
        "there was nothing of the shed's package in ARAM before the "
        "`PlayBGM`: the case does not look at whether it is uploaded again")
    now = audio.places_in_aram(sess)
    moved = sorted(m for m in were_there if now.get(m) != before[m])
    assert not moved, (
        "the flautist's `PlayBGM` uploaded again, or took out, %s of the %d "
        "samples that were already there: it laid the ARAM out from scratch "
        "for a package that does not fit anyway" % (moved, len(were_there)))
    missing = sorted(its_own - set(now))
    assert not missing, (
        "the flautist's song plays without the samples %s" % missing)
    assert silent <= FLUTE_CAP, (
        "the flautist's `PlayBGM` left the music silent for %d frames, and "
        "the cap is %d" % (silent, FLUTE_CAP))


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
