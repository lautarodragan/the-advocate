"""`MemorizeLocation`, `RecallToLocation` and the remembered song.

`RecallToLocation` is a `Teleport` with the map and the cell read from three
variables at run time, and `MemorizeLocation` writes those three with the
hero's place. **In the variables the map is the RM2k id**, not the
cartridge's index: a game can load it with a `ControlVars` and jump right
away —A Blurred Line's breaking floors do—, so the ROM translates it with
the `map_rm2k` table. See `remembered_place` in
`remembered_place_and_song.s`.

The place cases are tester pages, which go on across their `Teleport`s;
the song cases are the yard's director's, so that the songs are the yard's
package's and not the meadow's:

    place-fall          on the yard, variable 2407 at the promenade, 2408
                        and 2409 with the hero's cell, five rows less, and
                        the jump. Then a `ControlVars`, which has to run
                        **on the new map**
    place-there-and-return
                        remember on the yard, go to the promenade and
                        return to what was remembered
    place-absent        a map the cartridge does not carry: it does not jump
                        and goes on
    song-remembered     remember `Estro4-2`, play `Rv540-1` and go back
    song-remembered-same
                        remember the one playing and play it: it does not
                        start over

Music is not seen, so RAM is asked. It came from A Blurred Line's
`tests/rpgmaker/test_remembered_place.py`, in the ports, on 2026-11-30,
where the cases ran on its maps 60, 61, 6 and 3.
"""

import audio
from audio import song_index
from play import playing

YARD = 29
PROMENADE = 31
# The one the cases write at the end, to see that the page went on.
WENT_ON = 2413
MARK = 1234


def cell(sess):
    return sess.word("tile_x"), sess.word("tile_y")


def wait(sess, cond, limit, what):
    for _ in range(limit):
        if cond(sess):
            return
        sess.run(1)
    raise AssertionError("%s did not happen in %d ticks: map %d, cell %s"
                         % (what, limit, sess.map_(), cell(sess)))


def test_falling_leads_to_the_cell_below(core):
    """From the yard at (4,11) to the promenade at (4,6), the cell the
    variables say, and the page keeps running there."""
    sess = playing(core, "place-fall")
    wait(sess, lambda u: u.map_() == YARD, 400, "reaching the yard")
    wait(sess, lambda u: u.map_() == PROMENADE, 400, "falling to the promenade")
    wait(sess, lambda u: u.variable(WENT_ON) == MARK, 200,
         "the page going on after the jump")
    assert cell(sess) == (4, 6), (
        "the jump leaves the hero on the variables' cell, (4,6), and it ended "
        "up on %s" % (cell(sess),))
    assert sess.variable(2407) == PROMENADE
    assert (sess.variable(2408), sess.variable(2409)) == (4, 6)


def test_remember_and_return(core):
    """`MemorizeLocation` on the yard writes 29, 22 and 12 —the RM2k id, not
    the index—, and `RecallToLocation` from the promenade goes back there."""
    sess = playing(core, "place-there-and-return")
    wait(sess, lambda u: u.map_() == PROMENADE, 600, "reaching the promenade")
    remembered = tuple(sess.variable(v) for v in (2410, 2411, 2412))
    assert remembered == (YARD, 22, 12), (
        "what was remembered on the yard should be (29, 22, 12) and is %s"
        % (remembered,))
    wait(sess, lambda u: u.map_() == YARD, 600, "going back to the yard")
    wait(sess, lambda u: u.variable(WENT_ON) == MARK, 200,
         "the page going on after going back")
    assert cell(sess) == (22, 12), cell(sess)


def test_remembering_a_missing_map_does_not_jump(core):
    """Map 999 is not in the cartridge: the ROM does not jump, and the page
    goes on with the next command."""
    sess = playing(core, "place-absent")
    wait(sess, lambda u: u.variable(WENT_ON) == MARK, 600, "the page going on")
    assert sess.map_() == YARD and cell(sess) == (22, 12), (
        "a `RecallToLocation` to an absent map does not jump: it ended up on "
        "%d, %s" % (sess.map_(), cell(sess)))
    assert not sess.byte("jump_has")


def test_the_remembered_song_comes_back(core):
    """`MemorizeBGM` with `Estro4-2`, `PlayBGM` of `Rv540-1`, and
    `PlayMemorizedBGM` plays `Estro4-2` again."""
    sess = playing(core, "song-remembered")
    first = song_index(sess, "Estro4-2")
    second = song_index(sess, "Rv540-1")
    wait(sess, lambda u: u.word("song_current") == second, 600,
         "Rv540-1 playing")
    remembered = sess.byte("REMEMBERED_SONG")
    assert remembered == first, (
        "the remembered song is %d and should be Estro4-2, %d"
        % (remembered, first))
    wait(sess, lambda u: u.word("song_current") == first, 200,
         "Estro4-2 coming back")
    assert not sess.byte("music_off")


def test_playing_the_remembered_song_already_playing_does_not_restart_it(core):
    """It is `Game_System::BgmPlay` with the same name: it goes on from where
    it was. If it restarted, the stream would go back at some frame."""
    sess = playing(core, "song-remembered-same")
    song = song_index(sess, "Estro4-2")
    wait(sess, lambda u: u.word("song_current") == song, 600,
         "Estro4-2 playing")
    before = audio.stream_advance(sess)
    for _ in range(420):
        sess.run(1)
        now = audio.stream_advance(sess)
        assert now >= before, (
            "the stream went back from $%06X to $%06X: the remembered song "
            "restarted, and in RM2k the same song keeps playing"
            % (before, now))
        before = now
    assert not sess.running_a_page(), "the page did not reach the end"
    assert sess.word("song_current") == song
