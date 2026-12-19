"""A song the map and the battle share goes on, into the battle and back,
with the MSU-1 and without it.

RM2k asks for the battle's song with `Game_System::BgmPlay`, which with the
name that plays changes only the level, and asks for the map's the same way
on the way back. The SPC700 has to bring the battle's samples in between, and
until 2026-12-19 it fell silent for it, always, so as to move the song's own:
the song started over, twice. Now `battle_audio_load` leaves it playing, with
its samples where they are and the battle's around them.

And three things around that, on the reprise, map 620, whose conductor gives
the battle the song he plays, and its backstage, 621:

* a song that is fading out starts over, as RM2k's does;
* a package that does not fit around the song's samples, and would without
  them there, is loaded again in silence: nothing is left out for the song to
  go on. The backstage's is one: the song's two samples, put behind another song's
  on the reprise, leave two gaps where the backstage's other song does not fit;
* the Game Over screen's song is asked for the same way, and goes on too.
"""

import audio
from battle import (Fight, frames_until_game_over, in_the_game_over,
                    until_the_battle)
from msu_card import far
from play import boot, choose, go_to, playing
from test_battle_silence import (AUDIBLE, BACK, THEME, options, peak, plays,
                                 song, with_and_without)
from test_msu_tempos import talk

REPRISE, BACKSTAGE, LANDING = 620, 621, (10, 9)
SONG, OVERTURE, STRINGS = "Estro5-1", "Rv540-1", "Estro4-2"
# The conductor's options.
OVERTURES, THE_BATTLES, FADE, CURTAIN = range(4)
# The volume as a gain, in 128ths: the conductor plays it at 70 and gives it
# to the battle at 100.
AT_70, AT_100 = 63, 128


class Watch:
    """What the song did in every frame run from here on: the ones it was off,
    and the ones where its stream went back."""

    def __init__(self, sess, msu):
        self.off = self.back = 0
        run = sess.console.run
        self.at = audio.stream_advance(sess)

        def watched(frames=1, **how):
            for _ in range(frames):
                run(1, **how)
                if msu:
                    self.off += not far(sess, "MSU_PLAYING")[0]
                    continue
                self.off += bool(sess.byte("music_off"))
                at = audio.stream_advance(sess)
                self.back += at < self.at
                self.at = at

        sess.console.run = watched

    def went_on(self, where):
        assert (self.off, self.back) == (0, 0), (
            "%s: the song was off in %d frames, and went back %d times"
            % (where, self.off, self.back))


def at_the_reprise(tmp_path, core, msu, option=THE_BATTLES):
    """With `SONG` playing at 70, and the battle's: its samples behind the
    overture's, which the map's package has first."""
    sess = boot(core, **options(tmp_path, msu))
    go_to(sess, "Reprise")
    sess.until_control()
    assert (sess.map_(), sess.cell()) == (REPRISE, LANDING)
    conductor(sess, option)
    sess.until("the song", lambda: song(sess) == audio.song_index(sess, SONG),
               300)
    sess.run(60)
    return sess


def conductor(sess, option):
    talk(sess, "down")
    choose(sess, option)
    sess.until_control()


def in_a_battle(sess):
    until_the_battle(sess)
    fight = Fight(sess)
    fight.wait("COMMAND")
    return fight


def package_is_up(sess, package, *songs):
    """The effects of `package` and the samples of `songs` are in the ARAM."""
    wants = set(audio.package_samples(sess, package)[1])
    for name in songs:
        wants |= set(audio.song_samples(sess, audio.song_index(sess, name)))
    missing = sorted(wants - audio.samples_in_aram(sess))
    assert not missing, "package %d lacks %s" % (package, missing)


@with_and_without
def test_the_databases_song_goes_on_into_the_battle_and_back(tmp_path, core,
                                                            msu):
    """The tester's `battle-with-the-maps-song`, on the meadow."""
    sess = playing(core, "battle-with-the-maps-song", **options(tmp_path, msu))
    sess.until("the song",
               lambda: song(sess) == audio.song_index(sess, THEME), 600)
    watch = Watch(sess, msu)
    fight = in_a_battle(sess)
    package_is_up(sess, sess.symbol("BA_PACKAGE"))
    fight.play_out()
    fight.close()
    sess.console.run(BACK)
    watch.went_on("the meadow and its battle")
    assert song(sess) == audio.song_index(sess, THEME)
    assert peak(sess) >= AUDIBLE, "the song is not heard"


@with_and_without
def test_a_song_given_to_the_battle_goes_on_into_it_and_back(tmp_path, core,
                                                             msu):
    """By a `ChangeSystemBGM`, as the games that do it: in the battle's
    package it is a separate song, see `extra_separate`. Only its level
    changes."""
    sess = at_the_reprise(tmp_path, core, msu)
    where = None if msu else audio.places_in_aram(sess)
    watch = Watch(sess, msu)
    talk(sess, "right")
    fight = in_a_battle(sess)
    watch.went_on("into the battle")
    assert audio.level(sess)[0] == AT_100
    if not msu:
        package_is_up(sess, sess.symbol("BA_PACKAGE"), SONG)
        now = audio.places_in_aram(sess)
        for sample in audio.song_samples(sess, audio.song_index(sess, SONG)):
            assert now[sample] == where[sample], (
                "the sample %d of a song that plays moved" % sample)
    fight.play_out()
    fight.close()
    sess.until_control()
    watch.went_on("the battle and back")
    assert audio.level(sess)[0] == AT_70
    if not msu:
        package_is_up(sess, sess.cartridge.maps.index(REPRISE), SONG, OVERTURE)
    assert peak(sess) >= AUDIBLE, "the song is not heard"


def test_a_song_that_is_fading_out_starts_over(tmp_path, core):
    """RM2k's `music_stopping`: `BgmPlay` with the same name starts it. On the
    SPC700 the load is then in silence, as for any other song."""
    sess = at_the_reprise(tmp_path, core, False)
    conductor(sess, FADE)
    assert sess.byte("bgm_fade") == 1 and song(sess) is not None
    watch = Watch(sess, False)
    talk(sess, "right")
    in_a_battle(sess)
    assert watch.off and watch.back, "the fading song went on into the battle"
    plays(sess, SONG, False, "the battle")
    assert sess.byte("bgm_fade") == 0


def test_a_package_that_does_not_fit_around_the_song_is_loaded_in_silence(
        tmp_path, core):
    """The backstage, with the song where the reprise put it. Their package comes
    incomplete through the door, which lets the song go on whatever it
    costs, and is whole after the battle, the song from its start.

    The jump is asked from outside: a door there would have the converter
    lighten all three songs, so that what can arrive playing fits."""
    sess = at_the_reprise(tmp_path, core, False)
    backstage = sess.cartridge.maps.index(BACKSTAGE)
    sess.go_to_map(BACKSTAGE, *LANDING, ticks=60)
    sess.until_control()
    strings = set(audio.song_samples(sess, audio.song_index(sess, STRINGS)))
    assert strings - audio.samples_in_aram(sess), (
        "the backstage's package fits around the song: this exercises nothing")
    watch = Watch(sess, False)
    talk(sess, "right")
    fight = in_a_battle(sess)
    watch.went_on("into the battle")
    package_is_up(sess, sess.symbol("BA_PACKAGE"), SONG)
    fight.play_out()
    fight.close()
    sess.until_control()
    assert watch.off and watch.back, "the song went on"
    package_is_up(sess, backstage, SONG, STRINGS)
    plays(sess, SONG, False, "back in the backstage")


@with_and_without
def test_the_game_overs_song_goes_on_if_it_is_the_maps(tmp_path, core, msu):
    sess = at_the_reprise(tmp_path, core, msu)
    watch = Watch(sess, msu)
    talk(sess, "down")
    choose(sess, CURTAIN)
    assert frames_until_game_over(sess, 600) is not None, "no Game Over came"
    assert in_the_game_over(sess)
    sess.console.run(BACK)
    watch.went_on("into the Game Over")
    assert audio.level(sess)[0] == AT_100
    assert peak(sess) >= AUDIBLE, "the song is not heard"
