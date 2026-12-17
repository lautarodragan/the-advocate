"""On every way into a map, its events run once in the black, before it
shows: a parallel page's first run —a song, a tint, a picture, a tile— is
already there on the first frame that is seen.

It is easyrpg-player's `Scene_Map::PreUpdate`, `Game_Map::Update` with
`is_preupdate`: the common events and the map's, and not the hero, the
timer or the foreground, so an autostart page waits for the transition's
end. `FinishPendingTeleport2` runs it after any teleport, one inside the
same map too, and `Start2` on a new game and a loaded save; the way back
from a battle or a menu, `Continue`, does not. Until 2026-12-16 the ROM ran
none of it until the fade was over: see `black_pass` in the runtime's
`enter_map.s` and the task
`a-map-s-parallel-events-first-run-after-the-fade-in-not-in-its-black`.

Three maps. The overture, 160, has a song of its own and a parallel page
that plays another, tints, shows a picture and swaps the planks for stones;
a Metronome that counts the ticks in 2260, an autostart Usher that counts
its starts in 2261, a Trapdoor that jumps inside the map and a Prompter that
saves; and Stairs to the vestibule, 161, whose parallel page teleports at
once, so it is never seen, to the foyer, 162: there one parallel page erases
the screen, which in that run does not stick, and the other opens the save
screen, which waits for the map to show.

Seen red with the tools of b51ee95e, before the change, every one of them.
"""

from rm2k_snes_harness import SNES9X, golden, require

import audio
from play import CONTINUE, boot, forget_saves, go_to, pass_title, tap

OVERTURE, VESTIBULE, FOYER = 160, 161, 162
METRONOME, USHER, DRAUGHT, STAGEHAND, REGISTRAR = 2260, 2261, 2262, 2263, 2264
THE_MAPS, THE_EVENTS = "Estro4-2", "Estro5-1"


def dark(sess):
    """The console's brightness at zero: nothing is seen."""
    return sess.byte("brightness") == 0


def until_seen(sess, where, each=lambda: None):
    """From the black of the way into map `where` to the first tick it is
    seen on, with `each` called on every tick."""
    sess.until("the black", lambda: dark(sess), 300)
    for _ in range(300):
        each()
        if sess.map_() == where and not dark(sess):
            return
        sess.advance()
    raise AssertionError("map %d never showed" % where)


def down_the_stairs(core):
    """From the overture to the vestibule, on the black's first tick."""
    sess = boot(core)
    go_to(sess, "Overture")
    sess.until_control()
    while not sess.byte("fade"):
        sess.advance("left")
    return sess


def test_the_events_song_and_not_the_maps_is_the_one_heard(core):
    sess = boot(core)
    go_to(sess, "Overture")
    until_seen(sess, OVERTURE)
    assert audio.playing(sess) == audio.song_index(sess, THE_EVENTS), (
        "the map shows with song %s, and its event had to play %s"
        % (audio.playing(sess), THE_EVENTS))


def test_the_maps_song_does_not_sound_while_its_events_run(core):
    """The map's song starts first, and its stream waits on the first note:
    Vampires Dawn's map 172 let 80 ms of its own out in the black."""
    sess = boot(core)
    go_to(sess, "Overture")
    sess.until("the black", lambda: dark(sess), 300)
    maps_song = audio.song_index(sess, THE_MAPS)
    heads = set()
    for _ in range(300):
        sess.console.run(1)
        if audio.playing(sess) == maps_song and not sess.byte("music_off"):
            heads.add(sess.word("music"))
        if sess.map_() == OVERTURE and not dark(sess):
            break
    assert len(heads) == 1, (
        "the map's song was seen at %d places of its stream, and it had to "
        "stay on the first" % len(heads))


def test_what_the_event_draws_is_there_when_the_map_shows(core):
    sess = boot(core)
    go_to(sess, "Overture")
    until_seen(sess, OVERTURE)
    # Nothing moves on this map, so the first tick at full brightness is
    # the whole scene, and the fade has not let a single tick run.
    sess.until("full brightness", lambda: sess.byte("brightness") == 15, 60)
    assert sess.byte("fade"), "the fade is over: the capture proves nothing"
    sess.console.run(1)
    golden("pass-in-the-black", sess.image(), core)


def test_one_run_in_the_black_and_no_autostart_page(core):
    sess = boot(core)
    go_to(sess, "Overture")
    until_seen(sess, OVERTURE)
    assert sess.variable(METRONOME) == 1
    assert sess.variable(USHER) == 0, "the autostart page ran in the black"
    sess.until("the fade over", lambda: not sess.byte("fade"), 60)
    sess.run(5)
    assert sess.variable(USHER) == 1


def test_a_jump_inside_the_map_runs_them_once_too(core):
    sess = boot(core)
    go_to(sess, "Overture")
    sess.until_control()
    while not sess.byte("fade"):
        sess.advance("up")
    before = sess.variable(METRONOME)
    until_seen(sess, OVERTURE)
    assert sess.cell() == (15, 8)
    assert sess.variable(METRONOME) == before + 1


def test_a_loaded_save_runs_them_before_the_map_shows():
    """In snes9x alone: bsnes does not let the SRAM be zeroed after."""
    sess = boot(require(SNES9X))
    go_to(sess, "Overture")
    sess.until_control()
    while not sess.byte("fade"):
        sess.advance("up")
    sess.until_control()
    for _ in range(20):
        tap(sess, "a")
        if sess.byte("menu_open"):
            break
    sess.screen_up()
    saved = sess.variable(METRONOME)
    try:
        tap(sess, "a")
        sess.until_control()
        sess.reset()
        pass_title(sess, CONTINUE, 0)
    finally:
        forget_saves(sess)
    assert sess.map_() == OVERTURE
    # `ticks` starts at zero on the loop's first round: without the run
    # before it, the count is the rounds'.
    assert sess.variable(METRONOME) == saved + sess.word("ticks") + 1


def test_a_teleport_in_it_is_taken_in_the_same_black(core):
    sess = down_the_stairs(core)
    seen = []

    def look():
        if not dark(sess):
            seen.append(sess.map_())
    until_seen(sess, FOYER, look)
    assert set(seen) == {FOYER}, "maps %s were seen on the way" % sorted(set(seen))
    assert sess.variable(DRAUGHT) == 1


def test_an_erase_screen_in_it_does_not_stick_and_a_scene_waits(core):
    sess = down_the_stairs(core)
    until_seen(sess, FOYER)
    assert sess.variable(STAGEHAND) == 1
    assert sess.variable(REGISTRAR) == 1
    assert not sess.byte("menu_open"), "the save screen opened in the black"
    # The save screen opens once the map is shown, and has no ticks inside.
    sess.screen_up()
    assert sess.byte("brightness") == 15
    tap(sess, "b")
    sess.until("the page gone on", lambda: sess.variable(REGISTRAR) == 2, 60)
