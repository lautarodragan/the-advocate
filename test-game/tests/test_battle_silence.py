"""What a battle and the Game Over silence, and what they give back, with the
MSU-1 and without it.

RM2k's `Scene_Battle` notes the song that plays, asks for the battle's, and
`Game_Map::OnContinueFromBattle` asks for the one noted: each is a
`Game_System::BgmPlay`, and `(OFF)` there is `BgmStop`. The ROM's `(OFF)` is
$FF to `battle_bgm`, and the silence it made was the SPC700's alone: with a
track playing, the SPC700 is already silent and the track went on. Until
2026-12-17 the battle's track played on over a map where nothing had.

On the arena, where nothing plays: the Sentry, won; the Runner, fled from;
the Mourner, lost with its handler; and the Reaper, lost without one, whose
Game Over plays the database's song, `(OFF)`: there it is an empty song, not
$FF, and starting it always stopped the track. And the tester's cases, in
"Music", on the meadow with a song on, Kael in the party:

    battle-without-a-song      the battle's and the victory's at (OFF)
    victory-without-a-song     only the victory's; the battle's, another
    battle-with-the-maps-song  the map plays the battle's: it never stops
    game-over-without-a-song   the Game Over's at (OFF), and `GameOver`

With the MSU-1, on `release` with its tracks: `msu_card.py`. What is asked is
what the ROM says plays **and the core's audio**: a track goes on whatever
the RAM says.
"""

from array import array

import pytest

from rm2k_snes_harness import engine

import audio
from battle import (Fight, frames_until_game_over, in_the_game_over, talk,
                    to_the_arena, until_the_battle)
from msu_card import card, far
from play import boot, playing

SENTRY, RUNNER, MOURNER, REAPER = 18, 22, 6, 8
# The database's battle song, and the meadow's cases' too: the meadow has no
# room for a second one without taking rate from every sample of both, which
# `test_music_package.py` needs heavy.
THEME, THE_PIPERS = "Rv540-1", "Estro5-1"
# Below this a peak is the DSP's rounding, not a song.
AUDIBLE = 1000
# How long the map and its song are given to come back: the package's upload.
BACK = 400
# And the last hit's sound effects, to die out.
EFFECTS = 180
# How long is listened to, in frames.
WINDOW = 60

with_and_without = pytest.mark.parametrize("msu", (False, True),
                                           ids=("spc700", "msu1"))


def options(tmp_path, msu):
    return dict(rom=card(tmp_path / "card"), msu=True) if msu else {}


def song(sess):
    """The song that plays, from its track or from the SPC700, or None."""
    if far(sess, "MSU_PLAYING")[0]:
        return sess.word("song_current")
    return audio.playing(sess)


def peak(sess):
    sess.console.audio = bytearray()
    sess.console.run(WINDOW)
    return max(abs(s) for s in array("h", bytes(sess.console.audio)))


def is_silent(sess, where):
    sess.console.run(EFFECTS)
    assert song(sess) is None, "%s: song %d plays" % (where, song(sess))
    heard = peak(sess)
    assert heard < AUDIBLE, "%s: the audio peaks at %d" % (where, heard)


def plays(sess, name, msu, where):
    index = audio.song_index(sess, name)
    for _ in range(BACK):
        if song(sess) == index:
            break
        sess.console.run(1)
    assert song(sess) == index, "%s: %s does not play, and %s does" % (
        where, name, song(sess))
    assert far(sess, "MSU_PLAYING")[0] == msu, (
        "%s: not from where this test listens" % where)
    sess.console.run(BACK)
    assert peak(sess) >= AUDIBLE, "%s: %s is not heard" % (where, name)


def in_the_battle(sess):
    until_the_battle(sess)
    f = Fight(sess)
    f.wait("COMMAND")
    return f


def in_the_arena(tmp_path, core, msu, fighter):
    sess = boot(core, **options(tmp_path, msu))
    to_the_arena(sess)
    is_silent(sess, "the arena, before any battle")
    talk(sess, fighter)
    return sess


# --- over a map where nothing played -----------------------------------------

@with_and_without
def test_a_battle_won_leaves_the_silent_map_silent(tmp_path, core, msu):
    sess = in_the_arena(tmp_path, core, msu, SENTRY)
    f = in_the_battle(sess)
    plays(sess, THEME, msu, "the battle")
    f.play_out()
    f.close()
    sess.console.run(BACK)
    is_silent(sess, "back on the arena")


@with_and_without
def test_a_battle_fled_from_leaves_the_silent_map_silent(tmp_path, core, msu):
    sess = in_the_arena(tmp_path, core, msu, RUNNER)
    f = in_the_battle(sess)
    plays(sess, THEME, msu, "the battle")
    # Poked: fleeing is a roll.
    sess.console.write_ram(f.s["BA_ESCAPE"], [100])
    for _ in range(f.command("ESCAPE")):
        f.play_frames("down")
    f.play_frames()
    f.close()
    assert f.byte("BA_RESULT") == f.s["BA_ESCAPE_R"]
    sess.console.run(BACK)
    is_silent(sess, "back on the arena")


@with_and_without
def test_a_battle_lost_leaves_the_silent_map_silent(tmp_path, core, msu):
    sess = in_the_arena(tmp_path, core, msu, MOURNER)
    sess.until("the Mourner's box", sess.box_up, 600)
    sess.console.run(BACK)
    is_silent(sess, "the Mourner's box")


# --- the battle with no song of its own --------------------------------------

@with_and_without
def test_a_battle_without_a_song_is_silent_and_gives_the_maps_back(
        tmp_path, core, msu):
    sess = playing(core, "battle-without-a-song", **options(tmp_path, msu))
    f = in_the_battle(sess)
    assert f.byte("BA_SONG_PREV") == audio.song_index(sess, THEME)
    is_silent(sess, "the battle")
    f.play_out()
    assert f.byte("BA_RESULT") == engine.VICTORY
    is_silent(sess, "the victory")
    f.close()
    plays(sess, THEME, msu, "back on the meadow")


@with_and_without
def test_a_victory_without_a_song_silences_the_battles(tmp_path, core, msu):
    sess = playing(core, "victory-without-a-song", **options(tmp_path, msu))
    f = in_the_battle(sess)
    plays(sess, THE_PIPERS, msu, "the battle")
    f.play_out()
    assert f.byte("BA_RESULT") == engine.VICTORY
    is_silent(sess, "the victory")
    f.close()
    plays(sess, THEME, msu, "back on the meadow")


# --- the battle whose song is the map's --------------------------------------

def test_a_track_that_is_the_battles_too_never_stops(tmp_path, core):
    """`BgmPlay` with the song that plays lets it go on, into the battle and
    back: `battle_audio_load` silences the SPC700 for the new package, and
    not the track, which needs no samples. Stopped there it would be seen
    off for the whole load, and start over."""
    sess = playing(core, "battle-with-the-maps-song", **options(tmp_path, True))
    sess.until("the song", lambda: far(sess, "MSU_PLAYING")[0], 600)
    stopped = []
    run = sess.console.run

    def watched(frames=1):
        for _ in range(frames):
            run(1)
            if not far(sess, "MSU_PLAYING")[0]:
                stopped.append(sess.byte("menu_open"))

    sess.console.run = watched
    f = in_the_battle(sess)
    f.play_out()
    f.close()
    sess.console.run(BACK)
    assert not stopped, (
        "the track was off in %d frames: it started over" % len(stopped))
    assert song(sess) == audio.song_index(sess, THEME)
    assert peak(sess) >= AUDIBLE, "the track is not heard"


# --- the Game Over with no song ----------------------------------------------

def the_game_over_is_silent(sess):
    assert frames_until_game_over(sess, 600) is not None, "no Game Over came"
    assert in_the_game_over(sess)
    is_silent(sess, "the Game Over")


@with_and_without
def test_the_game_over_of_a_battle_is_silent(tmp_path, core, msu):
    sess = in_the_arena(tmp_path, core, msu, REAPER)
    the_game_over_is_silent(sess)


@with_and_without
def test_the_game_over_of_a_page_silences_the_maps(tmp_path, core, msu):
    sess = playing(core, "game-over-without-a-song", **options(tmp_path, msu))
    index = audio.song_index(sess, THEME)
    sess.until("the song", lambda: song(sess) == index, 600)
    the_game_over_is_silent(sess)
