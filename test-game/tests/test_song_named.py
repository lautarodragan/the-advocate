"""Which song is *on*, when none sounds: the one a `FadeOutBGM` cut, or
`(OFF)`.

RM2k keeps a name, `Game_System`'s `current_music`. A fade that ends leaves
it; `(OFF)` —a `PlayBGM` of it, a battle or an inn over a silent map— erases
it. And four things note it to give it back: a battle, an inn, a
`MemorizeBGM` and a save. So a song that had faded out comes back after a
battle, from its start, and a silence is given back as silence.

**What RPG_RT itself does was measured**, with the 2000 runtime under Wine
on this game and a `Harmony.dll` that writes down each call, on 2026-12-19:
every case here is one of those, and the calls are in the task
`a-song-faded-out-before-a-battle-does-not-come-back-after-it` of
the-advocate-work. Until that day the ROM noted whether anything *sounded*
for the battle, the inn and the save, and the last index played, silence or
not, for `MemorizeBGM`: `song_named` in `runtime/bgm_level.s`.

On the encore, map 600, with no song of its own. Below the landing the
conductor plays `Estro4-2` at 70, fades it out, asks for `(OFF)` or plays the
battle's song; on the left the prompter remembers, recalls or offers a night;
on the right a pest's Wisp has 1 HP; and behind, a save point.
"""

import audio
from battle import Fight, until_the_battle
from play import (CONTINUE, boot, choose, forget_saves, go_to, pass_title,
                  save_at_the_save_point)
from test_battle_silence import (is_silent, options, plays, song,
                                 with_and_without)
from test_msu_tempos import talk

ENCORE, LANDING = 600, (10, 9)
SONG, OTHER = "Estro4-2", "Rv540-1"
# The conductor's options, and the prompter's.
PLAY, FADE, STOP, ANOTHER = range(4)
REMEMBER, RECALL, SLEEP = range(3)
# (70/100)² in 128ths, the gain of each side: `Level` in rm2k-snes-bytecode.
AT_70 = (63, 63, 256)


def at_the_encore(tmp_path, core, msu):
    sess = boot(core, **options(tmp_path, msu))
    go_to(sess, "Encore")
    sess.until_control()
    assert (sess.map_(), sess.cell()) == (ENCORE, LANDING)
    return sess


def conductor(sess, option):
    talk(sess, "down")
    choose(sess, option)
    sess.until_control()


def prompter(sess, option):
    talk(sess, "left")
    choose(sess, option)
    if option == SLEEP:
        sess.until("the inn's choice", lambda: sess.byte("pick_active"), 300)
        choose(sess, 0)
    sess.until_control()


def a_battle(sess):
    talk(sess, "right")
    until_the_battle(sess)
    fight = Fight(sess)
    fight.wait("COMMAND")
    assert song(sess) == audio.song_index(sess, OTHER)
    fight.play_out()
    fight.close()
    sess.until_control()


def faded_out(sess):
    """`SONG` played and faded out: nothing sounds."""
    conductor(sess, PLAY)
    assert song(sess) == audio.song_index(sess, SONG)
    conductor(sess, FADE)
    sess.until("the fade's end", lambda: song(sess) is None, 120)


@with_and_without
def test_a_song_that_faded_out_comes_back_after_a_battle(tmp_path, core, msu):
    sess = at_the_encore(tmp_path, core, msu)
    faded_out(sess)
    a_battle(sess)
    plays(sess, SONG, msu, "back on the encore")
    assert audio.level(sess) == AT_70


@with_and_without
def test_a_song_that_faded_out_comes_back_after_a_night(tmp_path, core, msu):
    sess = at_the_encore(tmp_path, core, msu)
    faded_out(sess)
    prompter(sess, SLEEP)
    plays(sess, SONG, msu, "after the night")
    assert audio.level(sess) == AT_70


@with_and_without
def test_a_game_saved_after_a_fade_starts_with_the_song(tmp_path, core, msu):
    sess = at_the_encore(tmp_path, core, msu)
    faded_out(sess)
    sess.advance("up")
    sess.advance()
    save_at_the_save_point(sess)
    sess.reset()
    pass_title(sess, CONTINUE, 0)
    plays(sess, SONG, msu, "the loaded game")
    assert audio.level(sess) == AT_70
    forget_saves(sess)


@with_and_without
def test_a_song_stopped_does_not_come_back_after_a_battle(tmp_path, core, msu):
    """`PlayBGM` of `(OFF)`, and not a fade: there is no song to give back."""
    sess = at_the_encore(tmp_path, core, msu)
    conductor(sess, PLAY)
    conductor(sess, STOP)
    a_battle(sess)
    is_silent(sess, "back on the encore")


@with_and_without
def test_a_silence_is_remembered_as_silence(tmp_path, core, msu):
    """After a battle over a silent map, the last index the ROM played is the
    battle's song: remembered, it played."""
    sess = at_the_encore(tmp_path, core, msu)
    a_battle(sess)
    prompter(sess, REMEMBER)
    conductor(sess, PLAY)
    plays(sess, SONG, msu, "another song in between")
    prompter(sess, RECALL)
    is_silent(sess, "after recalling the silence")


@with_and_without
def test_recalling_with_nothing_remembered_silences(tmp_path, core, msu):
    """Dooms 2's map 1 does it: no page of the game remembers a song."""
    sess = at_the_encore(tmp_path, core, msu)
    conductor(sess, PLAY)
    plays(sess, SONG, msu, "before recalling")
    prompter(sess, RECALL)
    is_silent(sess, "after recalling")


@with_and_without
def test_a_song_that_faded_out_is_remembered(tmp_path, core, msu):
    """Ib's maps 140 and 150: fade, remember, `(OFF)`, and recall."""
    sess = at_the_encore(tmp_path, core, msu)
    faded_out(sess)
    prompter(sess, REMEMBER)
    conductor(sess, STOP)
    is_silent(sess, "after `(OFF)`")
    prompter(sess, RECALL)
    plays(sess, SONG, msu, "after recalling")
    assert audio.level(sess) == AT_70


@with_and_without
def test_the_remembered_song_travels_in_the_save(tmp_path, core, msu):
    """RM2k's `memorized_bgm`, with its level: saved with `(OFF)` on, loaded
    and recalled."""
    sess = at_the_encore(tmp_path, core, msu)
    conductor(sess, PLAY)
    prompter(sess, REMEMBER)
    conductor(sess, STOP)
    sess.advance("up")
    sess.advance()
    save_at_the_save_point(sess)
    sess.reset()
    pass_title(sess, CONTINUE, 0)
    sess.until("control after loading", sess.has_control, 600)
    is_silent(sess, "the loaded game")
    prompter(sess, RECALL)
    plays(sess, SONG, msu, "after recalling")
    assert audio.level(sess) == AT_70
    forget_saves(sess)
