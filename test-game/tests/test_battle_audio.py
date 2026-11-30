"""The battle's audio, and the HP and SP it leaves in the save.

**Silence does not change a pixel**: the battle screens' goldens give zero
with the battle mute. What is asked here is what `test_music_package.py`
asks of a map: what the ROM says it is playing, and whether what it says it
plays has its samples up.

The database's `battle_music` and `battle_end_music` are both Vivaldi's
RV 540, and its five battle sound effects are the RTP's; the arena brings
no song of its own. The fighters:

    the Sentry   the database's song, the victory's that goes on, and a
                 sound effect for each kind of hit
    the Bard     plays Op. 3 No. 4 over the arena first: it comes back when
                 the battle ends, with its samples; and with an MSU-1 track
                 playing, the battle still notes it
    the Piper    a `ChangeSystemBGM` of the battle's and the victory's to
                 Op. 3 No. 5 at 80
    the Drainer  Kael twenty HP and seven SP short, with no battle: saved at
                 the camp and loaded, they come back from the SRAM

They were A Blurred Line's `test_battle.py`, at its droid with test pages
and the HP and SP written to RAM, until 2026-11-30.
"""

from battle import Fight, Symbols, fight, hp, in_the_rom, in_the_wram, sp
from audio import package_samples, samples_in_aram, song_index, song_samples
import pytest

from play import (boot, forget_saves, go_home, load, save_at_the_camp,
                  to_the_camp)
from rm2k_snes_harness import core_name, engine
import rules

KAEL = 7
SENTRY, BARD, PIPER, DRAINER = 18, 35, 37, 38

# The name of the ROM's constant for each case of the handout.
PENDING_FOR = {"miss": "BA_SE_MISS",
               "actor_damage": "BA_SE_DAMAGE_ACTOR",
               "enemy_damage": "BA_SE_DAMAGE_ENEMY",
               "death": "BA_SE_DEATH"}


def at(core, x):
    sess = boot(core)
    fight(sess, x)
    return sess, Fight(sess)


def stream_cursor(sess):
    """Where the music stream is at: the three bytes of `music`. It
    advances on its own and never goes back while a song lasts, so seeing
    it **go down** is seeing a `music_start`."""
    low, high, bank = sess.console.ram(sess._ram("music"), 3)
    return low | (high << 8) | (bank << 16)


def test_the_battle_plays_the_databases_song(core):
    """`Scene_Battle`, on being built: `BgmPlay(GetSystemBGM(BGM_Battle))`,
    with the samples its stream writes in the ARAM: the song is noted in
    the audio package of the map that has the battle."""
    sess, f = at(core, SENTRY)
    song = sess.symbol("BA_SONG")
    assert song == song_index(sess, "Rv540-1")
    f.wait("COMMAND")
    assert sess.word("song_current") == song, (
        "the battle says it plays song %d and the battle's is %d"
        % (sess.word("song_current"), song))
    assert not sess.byte("music_off"), "the battle started silent"
    missing = sorted(set(song_samples(sess, song)) - samples_in_aram(sess))
    assert not missing, (
        "the battle's song sounds with samples %s not uploaded" % missing)


def test_winning_lets_the_victory_song_go_on(core):
    """`battle_end_music` is the same song, and the victory asks for it with
    `Game_System::BgmPlay`, which with the name already playing does not
    restart it: the stream's cursor does not go back."""
    sess, f = at(core, SENTRY)
    f.wait("COMMAND")
    before = None
    while f.mode() != "END":
        before = stream_cursor(sess)
        f.attack_turn()
    assert f.byte("BA_RESULT") == engine.VICTORY
    assert sess.word("song_current") == sess.symbol("BA_SONG_END")
    assert not sess.byte("music_off")
    assert stream_cursor(sess) > before, (
        "the victory's song is the battle's and has to go on: the stream "
        "went back to $%06X from $%06X" % (stream_cursor(sess), before))


def test_when_done_the_bards_song_comes_back(core):
    """RM2k's `before_battle_music`: noted on entering, put back by
    `Game_Map` on returning, with its samples, which the battle's package
    evicts."""
    sess = boot(core)
    from battle import talk, to_the_arena, until_the_battle
    to_the_arena(sess)
    talk(sess, BARD)
    until_the_battle(sess)
    song = song_index(sess, "Estro4-2")
    f = Fight(sess)
    f.wait("COMMAND")
    assert f.byte("BA_SONG_PREV") == song, (
        "the battle noted $%02X as the map's song" % f.byte("BA_SONG_PREV"))
    assert sess.word("song_current") == sess.symbol("BA_SONG")
    f.play_out()
    f.close()
    # Putting the map's package back is some 65 frames: `close` returns as
    # soon as `menu_open` goes off.
    for _ in range(300):
        if sess.word("song_current") == song and not sess.byte("music_off"):
            break
        sess.console.run(1)
    assert not sess.byte("music_off"), "the arena was left mute"
    assert sess.word("song_current") == song, (
        "song %d had to come back and %d was left"
        % (song, sess.word("song_current")))
    missing = sorted(set(song_samples(sess, song)) - samples_in_aram(sess))
    assert not missing, (
        "the Bard's song came back with samples %s not uploaded" % missing)


def test_with_an_msu_track_the_battle_notes_the_map_song(core):
    """With a CD track playing, `music_start` leaves the SPC700 silent on
    purpose —`music_off` at 1—, and a battle that looked only at that would
    note $FF and silence the map on returning. The tests run without MSU-1,
    so the state a playing track leaves is written by hand, after the Bard
    plays and before the battle opens."""
    sess = boot(core)
    from battle import face, to_the_arena, until_the_battle
    to_the_arena(sess)
    face(sess, BARD)
    sess.console.hold("a")
    sess.console.run(4)
    sess.console.hold()
    song = song_index(sess, "Estro4-2")
    for _ in range(120):
        if sess.word("song_current") == song:
            break
        sess.console.run(1)
    sess.console.write_ram(sess.symbol("MSU_PLAYING") & 0xFFFF, [1])
    sess.put_byte("music_off", 1)
    until_the_battle(sess)
    f = Fight(sess)
    assert f.byte("BA_SONG_PREV") == song, (
        "with an MSU-1 track playing the battle noted $%02X as the map's "
        "song, and it was %d" % (f.byte("BA_SONG_PREV"), song))


def test_a_change_system_bgm_gives_the_battle_its_song(core):
    """The Piper's `ChangeSystemBGM`s: the battle plays Op. 3 No. 5 at 80,
    with its samples and the battle's sound effects up —a song of the
    battle's package, uploaded first, see `battle_extra_l`—; and winning
    keeps it."""
    sess, f = at(core, PIPER)
    song = song_index(sess, "Estro5-1")
    assert song != sess.symbol("BA_SONG")
    f.wait("COMMAND")
    assert sess.word("song_current") == song
    assert not sess.byte("music_off")
    level = sess.console.ram(in_the_wram(sess.symbol("BGM_NOW")), 2)
    assert tuple(level) == (82, 82), "the song is not at 80: %s" % level
    missing = sorted(set(song_samples(sess, song)) - samples_in_aram(sess))
    assert not missing, "the battle's song sounds without samples %s" % missing
    _, effects = package_samples(sess, sess.symbol("BA_PACKAGE"))
    missing = sorted(set(effects) - samples_in_aram(sess))
    assert not missing, (
        "the battle's song went up and its sound effects %s did not" % missing)
    f.play_out()
    assert f.byte("BA_RESULT") == engine.VICTORY
    assert sess.word("song_current") == song


# --- the hits' sound effects -------------------------------------------------

def sample_sound(sess, index):
    """The sample a row of `sound_table` gets, read from the cartridge:
    seven bytes per entry and the sample is the first one."""
    with open(sess.cartridge.rom, "rb") as f:
        rom = f.read()
    return rom[in_the_rom(sess.symbol("sound_table")) + 7 * index]


def se_fired(sess):
    """The sample of the effect the ROM has just left pending, on whichever
    of the two effect voices is the most recent."""
    def state(prefix):
        ram = sess.console.ram
        new = ram(sess._ram(prefix + "NEW"), 7)
        left = ram(sess._ram(prefix + "FRAMES"), 2)
        pending = ram(sess._ram(prefix + "PENDING"), 1)[0]
        left = left[0] | left[1] << 8
        sounding = (new[5] | new[6] << 8) - left
        silent = not pending and not left
        return silent, (-1 if pending else sounding), new[0]
    return min(state("SE_"), state("SE2_"))[-1]


def watch_the_hits(sess, f, expected):
    seen = set()
    s = Symbols(sess)
    for _ in range(30):
        if f.mode() != "MESSAGE":
            break
        if f.byte("BA_MTYPE") != s["BA_MSG_ATTACK"]:
            f.play_frames()
            continue
        damage = f.word(s["BA_MDMG"])
        target = f.byte("BA_MTGT")
        who = f.byte("BA_MWHO")
        if damage == 0xFFFF:
            which = "miss"
        elif target < s["BA_PARTY_MAX"]:
            which = "actor_damage"
        elif f.combatant_hp(target) == 0:
            which = "death"
        else:
            which = "enemy_damage"
        if who >= s["BA_PARTY_MAX"]:
            first, pending = "attack", which
        else:
            first, pending = which, None
        assert se_fired(sess) == expected[first], (
            "the hit had to sound with %s —sample %d— and it sounded with %d"
            % (first, expected[first], se_fired(sess)))
        next_se = f.word(s["BA_SE2"])
        if pending is None:
            assert next_se == 0xFFFF, "a hit by the party leaves no effect pending"
        else:
            assert next_se == s[PENDING_FOR[pending]], (
                "an enemy's hit had to leave %s pending and it left $%04X"
                % (pending, next_se))
        seen.add(first)
        f.play_frames()
    return seen


def test_the_hit_sounds_with_its_own_sound_effect(core):
    """Which of the database's five effects comes out on each hit,
    easyrpg's handout (`BATTLE_AUDIO_SE` in the event compiler): a miss is
    the dodge's, hitting an actor the actor's, an enemy the enemy's unless
    it kills it, which is the death's; an enemy's hit sounds its attack
    first and leaves the damage's pending in `BA_SE2`."""
    sess, f = at(core, SENTRY)
    f.wait("COMMAND")
    s = Symbols(sess)
    expected = {
        "miss": sample_sound(sess, s["BA_SE_MISS"]),
        "attack": sample_sound(sess, s["BA_SE_ATTACK"]),
        "enemy_damage": sample_sound(sess, s["BA_SE_DAMAGE_ENEMY"]),
        "actor_damage": sample_sound(sess, s["BA_SE_DAMAGE_ACTOR"]),
        "death": sample_sound(sess, s["BA_SE_DEATH"]),
    }
    assert len(set(expected.values())) == 5, (
        "the database's five effects are five samples: %r" % expected)
    seen = set()
    for _ in range(8):
        if f.mode() == "END":
            break
        alive = len([k for k in range(3) if f.combatant_hp(k)])
        for _ in range(alive):
            for _ in range(400):
                if f.mode() != "COMMAND":
                    break
                f.play_frames()
            for _ in range(400):
                if f.mode() != "TARGET":
                    break
                f.play_frames()
        seen |= watch_the_hits(sess, f, expected)
    assert {"attack", "enemy_damage"} <= seen, (
        "the battle has to sound an enemy's attack and a hit on it: %r" % seen)


# --- the HP and SP through the save ------------------------------------------

def test_hp_and_sp_travel_in_the_save(core):
    """`FAR_HP` and `FAR_SP` in `save_table`: the Drainer leaves Kael short,
    the camp saves, and after a reset —the SRAM survives it— loading gives
    them back. Without the table's rows they would come back full.

    In snes9x alone, and the save forgotten afterwards, as `test_save.py`
    does: bsnes keeps the SRAM from one test to the next, and the title of
    the ones after would find this game."""
    if core_name(core) == "bsnes":
        pytest.skip("bsnes keeps the SRAM between tests and does not let it "
                    "be cleared")
    sess = boot(core)
    try:
        hp_and_sp_through_the_save(sess)
    finally:
        forget_saves(sess)


def hp_and_sp_through_the_save(sess):
    from battle import talk, to_the_arena
    to_the_arena(sess)
    talk(sess, DRAINER)
    for _ in range(20):
        if sess.has_control():
            break
        sess.press("a")
    kael = rules.actor(KAEL)
    assert (hp(sess, KAEL), sp(sess, KAEL)) == (kael.hp_max - 20,
                                                kael.sp_max - 7)
    go_home(sess)
    to_the_camp(sess)
    save_at_the_camp(sess)
    load(sess)
    assert (hp(sess, KAEL), sp(sess, KAEL)) == (kael.hp_max - 20,
                                                kael.sp_max - 7), (
        "the HP and SP did not come back from the SRAM")
