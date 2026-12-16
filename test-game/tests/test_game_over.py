"""`GameOver` from a page: the map fades to black, the database's Game Over
picture fades in, and A goes back to the title.

RM2k's `Scene_Gameover`: the picture the LDB's `System` names —here
`GameOver/GameOver.png`, drawn by a script for this—, and on the button the
title. `runtime/game_over.s` draws it only when the cartridge carries one,
`GAME_OVER_TILES`; without one the command goes straight back to the title.
Losing a battle reaches the same screen by another door, and is the
battle's to test.

The tester's `game-over`, in its "Camp" group: the command alone.
"""

from rm2k_snes_harness import golden

from play import TITLE_HEADROOM, playing, tap

# How many frames the screen is given to fade the map out and itself in:
# 16 levels of 2 frames, then 16 of 5, with room to spare.
FADES = 200


def test_the_picture_and_back_to_the_title(core):
    sess = playing(core, "game-over")
    assert sess.symbol("GAME_OVER_TILES"), (
        "the cartridge carries no Game Over picture: the database names one")
    for _ in range(FADES):
        sess.console.run(1)
        if sess.byte("GO_WAIT"):
            break
    assert sess.byte("GO_WAIT"), "the Game Over screen is not waiting for a button"
    sess.console.run(10)
    golden("game-over", sess.image(), core)
    tap(sess, "a")
    # The fade out and the reset, which is the title.
    sess.console.run(FADES + TITLE_HEADROOM)
    assert sess.word("ticks") == 0, "the game is running after the Game Over"
    golden("game-over-title", sess.image(), core)


# --- losing a battle without a defeat handler --------------------------------
#
# In RM2k an `EnemyEncounter` whose `defeat_mode` is 0 brings no handler
# block: losing is not a branch of the page but `Scene_Gameover`. The
# compiler gives it the defeat target `BATTLE_LOSE` —$FFFF, impossible inside
# a page—; the ROM notes it before fighting and, the battle lost, shows the
# screen, and on A leaves with a `jml reset` (`runtime/game_over.s`).
#
# The arena's Reaper takes the whole team's HP, lethally, and then calls the
# Sentry with no defeat handler; the Mourner does the same with one, the
# control: there the page goes on. Nobody standing, `battle_run` answers
# defeat before opening the screen, so no dice roll is in the way.
#
# A random encounter starts the battle **without bytecode** —`battle_start`
# from `move_hero`—, so there is no `op_battle` to note the target: losing
# one returned control to the map with the party at zero, and from then on
# every battle was lost on its own. A random encounter cannot bring a
# handler, so its defeat is always the Game Over, as in RM2k. The Hexer
# takes the team's HP and sends the hero to the field, where the Wasps come.
#
# They were A Blurred Line's `test_game_over.py`, on test pages that wrote
# the party's HP to RAM and on `test-special`'s `--test-encounters 8`, until
# 2026-11-30.

from battle import (frames_until_game_over, frames_until_reset,  # noqa: E402
                    in_battle, in_the_game_over, pass_the_game_over, talk,
                    to_the_arena, walk_into_a_battle)
from play import boot, go_to  # noqa: E402

REAPER, MOURNER, HEXER = 8, 6, 4
# From the battle the screen takes the longest to wait for the key: the
# battle's fade, the screen's upload and its fade-in, with double to spare.
GAME_OVER_CAP = 600
# A step in the field is 16 frames, and the battle comes on the eighth.
FIELD_CAP = 1200


def at(core, x):
    sess = boot(core)
    to_the_arena(sess)
    talk(sess, x)
    return sess


def back_on_the_title(sess, core):
    """A on the Game Over, the reset, and the title, as on power-on."""
    assert pass_the_game_over(sess, GAME_OVER_CAP) is not None, (
        "the Game Over screen took A and the ROM did not reset")
    sess.console.run(FADES + TITLE_HEADROOM)
    assert sess.word("ticks") == 0, "the game is running after the Game Over"
    golden("game-over-title", sess.image(), core)


def test_losing_without_a_handler_shows_the_game_over(core):
    sess = at(core, REAPER)
    assert frames_until_game_over(sess, GAME_OVER_CAP) is not None, (
        "the team fell, the battle had no defeat handler, and no Game Over "
        "came in %d frames" % GAME_OVER_CAP)
    sess.console.run(10)
    golden("game-over", sess.image(), core)
    assert frames_until_reset(sess, limit=300) is None, (
        "the Game Over screen left on its own, without anyone pressing")
    assert in_the_game_over(sess)
    back_on_the_title(sess, core)


def test_losing_with_a_handler_is_not_game_over(core):
    """The control: the same lost battle, with the defeat pointing at the
    page, which goes on to its box."""
    sess = at(core, MOURNER)
    assert frames_until_game_over(sess, limit=300) is None, (
        "the Game Over came with a battle that has a defeat handler: then the "
        "Reaper's is not caused by BATTLE_LOSE")
    sess.until("the Mourner's box", sess.box_up, 600)
    assert frames_until_reset(sess, limit=60) is None


def test_losing_a_random_encounter_is_game_over(core):
    sess = at(core, HEXER)
    sess.until("control in the field",
               lambda: sess.cell()[1] > 20 and sess.has_control(), 600)
    # Nobody standing, the battle is lost before its screen opens: walk
    # until the Game Over, not until a battle.
    for _ in range(FIELD_CAP + GAME_OVER_CAP):
        if in_the_game_over(sess):
            break
        sess.console.hold("up")
        sess.console.run(1)
    sess.console.hold()
    assert in_the_game_over(sess), (
        "a random encounter was lost and no Game Over came: a battle nobody "
        "started from a page has to end there too")
    sess.console.run(10)
    golden("game-over", sess.image(), core)
    back_on_the_title(sess, core)


def test_the_field_with_the_team_standing_is_a_battle(core):
    """The control: the field with the team standing opens its battle, and
    no Game Over."""
    sess = boot(core)
    go_to(sess, "Arena field")
    sess.until("control in the field", sess.has_control, 600)
    walk_into_a_battle(sess, "up", FIELD_CAP)
    assert in_battle(sess)
    assert frames_until_game_over(sess, limit=300) is None


# --- `ReturntoTitleScreen` ---------------------------------------------------
#
# Until 2026-09-28 it shared an opcode with `GameOver`, when neither drew
# anything. It is `OP_RETURN_TO_TITLE`, and it goes straight to the title:
# without the Game Over screen. The tester's `return-to-title`, in "Camp".

def test_returning_to_the_title_skips_the_game_over(core):
    sess = playing(core, "return-to-title")
    seen = False
    for _ in range(300):
        seen = seen or in_the_game_over(sess)
        before = sess.word("ticks")
        sess.console.run(1)
        if sess.word("ticks") < before:
            break
    else:
        raise AssertionError("the page called ReturntoTitleScreen and the ROM "
                             "stayed on the map")
    assert not seen, "ReturntoTitleScreen went through the Game Over screen"
    sess.console.run(FADES + TITLE_HEADROOM)
    golden("game-over-title", sess.image(), core)


# --- the song a `ChangeSystemBGM` gives the screen ---------------------------
#
# RM2k's slot 6 of `ChangeSystemBGM` is the Game Over's song, which
# `Scene_Gameover` plays at the level the command gave. The ROM keeps it as
# the third of `SYS_SONGS`, and the screen uploads it alone, apart in its
# package: `game_over_audio` in runtime/bgm_level.s. The tester's
# `game-over-song`, in "Camp": `Estro4-2` at volume 70, then `GameOver`; the
# database names no Game Over song, so before the change the screen is
# silent. Seen red with the tools before the change. Dooms 2 does it once,
# "Everlasting battle with Jack".

import audio  # noqa: E402

GIVEN = "Estro4-2"


def test_the_song_a_change_system_bgm_gave_it(core):
    sess = playing(core, "game-over-song")
    # The screen ticks nothing: frames, as the picture's test counts them.
    for _ in range(FADES):
        sess.console.run(1)
        if sess.byte("GO_WAIT"):
            break
    assert sess.byte("GO_WAIT"), "the Game Over screen is not waiting for a button"
    song = audio.song_index(sess, GIVEN)
    assert audio.playing(sess) == song, (
        "the screen does not play the song it was given")
    assert set(audio.song_samples(sess, song)) <= audio.samples_in_aram(sess), (
        "the song plays without its samples in ARAM")
    # Volume 70: (70/100)² × 128, rounded; the tempo as written.
    assert audio.level(sess) == (63, 63, 256)
