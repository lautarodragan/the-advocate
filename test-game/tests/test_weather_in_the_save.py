"""The weather in the saved game: its type and its strength, which RM2k keeps
in `SaveScreen` beside the tint.

The outfitter's, map 54, from the guide: the weathercock at the hero's right
makes it rain, the weakest rain, and nothing on the map asks for it again. So
a game saved there under the rain, with the pause menu, has to bring the rain
from the save; until 2026-12-23 it loaded dry. That the console is really
reset is `load`'s.

The sandstorm is not here, since no page of the test game asks for one:
Zounds' is `tests/test_zounds_sandstorm.py`, in the ports. Nor is the weather
the debug screen forces off: that is `test_debug_screen.py`'s.
"""

from arrival import guided
from play import close_the_boxes, forget_saves, load, save_through_the_menu, walk_and_talk

OUTFITTER = 54


def weather(sess):
    """The type, the strength and how many drops there are."""
    return tuple(sess.console.ram(sess._ram("far_weather"), 3))


def alive(sess):
    """How many drops are falling."""
    drops = sess.console.ram(sess._ram("far_rain"),
                             3 * sess.symbol("RAIN_DROPS_MAX"))
    return sum(1 for life in drops[2::3] if life)


def test_the_rain_comes_back_with_the_saved_game(core):
    sess = guided(core, "Outfitter", OUTFITTER)
    try:
        sess.until_control()
        walk_and_talk(sess, "right")
        close_the_boxes(sess)
        rain = (sess.symbol("WEATHER_RAIN"), 0, sess.symbol("RAIN_DROPS_0"))
        assert weather(sess) == rain
        save_through_the_menu(sess)
        load(sess)
        assert sess.map_() == OUTFITTER
        assert weather(sess) == rain, "loaded, the weather is %s" % (weather(sess),)
        sess.run(60)
        assert alive(sess), "it rains, and no drop falls"
    finally:
        forget_saves(sess)


def test_a_dry_game_loads_dry(core):
    sess = guided(core, "Outfitter", OUTFITTER)
    try:
        sess.until_control()
        save_through_the_menu(sess)
        # Rain after saving, which the load has to take away.
        walk_and_talk(sess, "right")
        close_the_boxes(sess)
        load(sess)
        assert weather(sess) == (0, 0, 0)
    finally:
        forget_saves(sess)
