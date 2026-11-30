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
