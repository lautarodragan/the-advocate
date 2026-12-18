"""Playing the test game the way a person does: from the meadow, to the
guide's signpost or the tester's board, and down their menus.

The tests used to reach a case by writing the case variable before the
first frame, and a map by asking the ROM for a door's fade from outside.
Since 2026-11-22 the cases are the game's own —the tester's menus, written
by `hub.py`— and the maps are the guide's teleports, so a test starts the
way the player does, and what it tests is reached by the same path. Where
a test still pokes the RAM it says why on that line.

**The way to a case is not drawn** —the title, the walk to the board or
the signpost, their menus, the teleport—: nobody looks at it, it is most of
what the suite runs, and drawing is two fifths of a frame. A test that
looks at the screen as soon as it gets there says `seen=True`, and one that
forgets to is told so by the harness, instead of being shown an old frame
—see `retro.Console.unseen`—. What is on the way is looked at by the tests
that are about it: the title's, the meadow's, the hub's.

Choosing in a `ShowChoice` is A Blurred Line's `mark` and `confirm`, from
its playthrough in the ports, with its three traps: the window does not
look at the pad while it is typed, a press can be lost, and an extra A
chooses.
"""

import contextlib

from rm2k_snes_harness import Session

import hub

MEADOW = 1
# Where the game starts, and where the Way Home brings the hero back.
START = (10, 10)
# A press lost to the round the ROM did not read the pad on is repeated;
# this many per option is generous.
INSIST = 6
# How long A is held, and then let go, in frames: a tick is a frame or a
# few, and the ROM reads the pad once a tick.
FRAMES_HELD = 4


# The title's menu, RPG_RT's: "New Game", "Continue" —greyed, and doing
# nothing, while no slot has a game—, and "Shutdown".
NEW_GAME, CONTINUE, SHUTDOWN = 0, 1, 2
# The frames the title is given to be up before a press, and the slot screen
# after one: the title decompresses its picture and uploads it with the
# screen off, and a press then is lost. Generous, since the screen waits.
TITLE_HEADROOM = 30


def has_title(sess):
    """Whether the cartridge boots on a title screen: `release` does, and
    `test-vblank` starts on its map."""
    return bool(sess.symbol("TITLE_MENU_N"))


def tap(sess, button):
    """A press on a screen with no ticks —the title, the slot screen—: two
    frames held and two let go, as A Blurred Line's
    `_go_down_and_choose`."""
    sess.console.hold(button)
    sess.console.run(2)
    sess.console.hold()
    sess.console.run(2)


def cursor_to(sess, option, what):
    """Down, a tap at a time, until the title's or the slot screen's
    cursor —both `title_sel`— is on `option`, from zero."""
    for _ in range(INSIST * 4):
        if sess.byte("title_sel") == option:
            return
        tap(sess, "down")
    raise AssertionError("the %s's cursor did not reach %d: it is on %d"
                         % (what, option, sess.byte("title_sel")))


def screen_opened(sess, frames=60):
    """Hardware frames until a screen with no ticks —the slot screen— is
    open: whether a press opened it."""
    for _ in range(frames):
        sess.console.run(1)
        if sess.byte("menu_open"):
            return True
    return False


def in_game(sess, frames=60):
    """Hardware frames until the game's clock runs, which it does not on
    the title nor on the slot screen: whether the title was left."""
    before = sess.word("ticks")
    for _ in range(frames):
        sess.console.run(1)
        if sess.word("ticks") != before:
            return True
    return False


def pass_title(sess, option=NEW_GAME, slot=0):
    """Chooses `option` on the title, and with "Continue" `slot` on the
    slot screen it opens, and returns once the game's clock runs. A press
    can be lost to an upload, so A is insisted on until the screen is
    left."""
    sess.console.run(TITLE_HEADROOM)
    cursor_to(sess, option, "title")
    if option == CONTINUE:
        for _ in range(INSIST):
            tap(sess, "a")
            if screen_opened(sess):
                break
        sess.screen_up()
        cursor_to(sess, slot, "slot screen")
    for _ in range(INSIST):
        tap(sess, "a")
        if in_game(sess):
            sess.tick = 0
            return
    raise AssertionError("A on the title's option %d did not start the game"
                         % option)


def way(sess, seen):
    """What the way somewhere runs in: undrawn, unless the test looks at the
    screen right after it, or on the way."""
    return contextlib.nullcontext() if seen else sess.console.unseen()


def boot(core, seen=False, **options):
    """The game as it boots, once the player can move: through the title's
    "New Game", as a player starts it."""
    sess = Session(core, **options)
    with way(sess, seen):
        if has_title(sess):
            pass_title(sess)
        sess.until("control on the meadow",
                   lambda: sess.map_() == MEADOW and sess.has_control(), 600)
    return sess


def load(sess, slot=0, seen=False):
    """The console reset —the SRAM survives it and the WRAM does not— and
    the game in `slot` loaded from the title's "Continue", until the player
    has control."""
    with way(sess, seen):
        sess.reset()
        pass_title(sess, CONTINUE, slot)
        sess.until("control after loading", sess.has_control, 600)
    return sess


def choice_ready(sess):
    """A `ShowChoice` on screen, whole, looking at the pad."""
    return bool(sess.byte("pick_active") and sess.box_up())


def choose(sess, option, limit=600):
    """Waits for the next `ShowChoice` and picks option `option`, from zero:
    down a press at a time, looking at the cursor between presses, and A
    until the window lets it go."""
    sess.until("a choice", lambda: choice_ready(sess), limit)
    n = sess.byte("pick_n")
    assert 0 <= option < n, "the choice has %d options and %d was asked for" % (n, option)
    for _ in range(n * INSIST):
        if sess.byte("pick_sel") == option:
            break
        sess.press("down")
    assert sess.byte("pick_sel") == option, (
        "the cursor did not reach option %d: it is on %d"
        % (option, sess.byte("pick_sel")))
    # A, in frames and not ticks, looking at the window after each: the
    # option taken may open a screen with no ticks inside —`OpenSaveMenu`—,
    # and a press that waited for a tick would wait for ever.
    for _ in range(INSIST * 2):
        sess.console.hold("a")
        for _ in range(FRAMES_HELD):
            sess.console.run(1)
            if not choice_ready(sess):
                sess.console.hold()
                return
        sess.console.hold()
        for _ in range(FRAMES_HELD):
            sess.console.run(1)
            if not choice_ready(sess):
                return
    raise AssertionError("the choice did not take A")


def talk_to(sess, direction):
    """From the start cell, walks `direction` until the signpost or the
    board stops the hero, and presses A on it: the board is right below
    the start, which the hero faces when the game boots and when the Way
    Home brings them back, so for it there is nothing to walk."""
    assert sess.map_() == MEADOW and sess.cell() == START, (
        "the hub is walked to from the meadow's start, and the hero is on "
        "map %d, at %s" % (sess.map_(), sess.cell()))
    if direction == "down":
        assert sess.byte("hero_dir") == sess.symbol("DIR_DOWN"), (
            "the hero is on the start cell but not facing the board")
    else:
        sess.walk_until_blocked(direction)
    # A press can be lost —the first one after the boot is—: repeated until
    # the page starts, and never once it has.
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page():
            return
    raise AssertionError("pressing A in front of the %s started nothing"
                         % ("board" if direction == "down" else "signpost"))


def go_to(sess, label, seen=False):
    """The guide's teleport `label`, from the meadow's start; returns as
    soon as the hero is on another map, which may start a page of its own
    on arriving."""
    with way(sess, seen):
        talk_to(sess, "left")
        for option in hub.guide_paths()[label]:
            choose(sess, option)
        sess.until("on another map", lambda: sess.map_() != MEADOW, 600)


def run_case(sess, name, seen=False):
    """The tester's case `name`, chosen from the meadow's start. It returns
    as soon as the last choice is taken: the case's commands are what runs
    next, as they did when the harness chose it at boot."""
    with way(sess, seen):
        talk_to(sess, "down")
        for option in hub.tester_paths()[name]:
            choose(sess, option)


def walk_and_talk(sess, direction):
    """Walks `direction` until something stops the hero, and presses A on
    it until its page starts: on a map whose events stand where walking
    from the guide's landing cell stops, as the reading room's do."""
    sess.walk_until_blocked(direction)
    for _ in range(INSIST):
        sess.press("a")
        if sess.running_a_page():
            return
    raise AssertionError("pressing A after walking %s started nothing, at %s"
                         % (direction, sess.cell()))


def playing(core, name, seen=False, **options):
    """A game booted and the tester's case `name` chosen: what
    `Session(core, case=name)` was before the cases were the game's."""
    sess = boot(core, **options)
    run_case(sess, name, seen)
    return sess


def go_home(sess):
    """The Way Home, from the pause menu: its first option is the items,
    and the Way Home the first of them when the hero carries nothing
    else."""
    sess.choose("b")
    sess.screen_up()
    sess.choose("a")
    sess.choose("a")
    sess.until("back on the meadow",
               lambda: sess.map_() == MEADOW and sess.has_control(), 600)


# The camp, map 33: the save point right of where the guide lands the hero,
# facing it; Wren to the left, and Bartholomew up from in front of her, who
# join the party when talked to.
CAMP = 33
CAMP_LANDING = (11, 8)


def to_the_camp(sess, seen=False):
    """The guide's teleport to the camp, until the player has control."""
    with way(sess, seen):
        go_to(sess, "Camp")
        sess.until("control on the camp",
                   lambda: sess.map_() == CAMP and sess.has_control(), 600)


def save_at_the_camp(sess, slot=0, cancel=False):
    """From the camp's landing, A on the save point and `slot` on the slot
    screen it opens —or B—, until the player has control again."""
    assert sess.map_() == CAMP and sess.cell() == CAMP_LANDING, (
        "the save point is talked to from the camp's landing, and the hero "
        "is on map %d, at %s" % (sess.map_(), sess.cell()))
    save_at_the_save_point(sess, slot, cancel)


def save_at_the_save_point(sess, slot=0, cancel=False):
    """A on the save point the hero faces and `slot` on the slot screen it
    opens —or B—, until the player has control again."""
    # A in frames and not ticks: the slot screen opens inside the page, and
    # inside it there are none.
    for _ in range(INSIST):
        sess.console.hold("a")
        sess.console.run(FRAMES_HELD)
        sess.console.hold()
        if screen_opened(sess):
            break
    sess.screen_up()
    if cancel:
        tap(sess, "b")
    else:
        cursor_to(sess, slot, "slot screen")
        tap(sess, "a")
    sess.until_control()


def forget_saves(sess):
    """The SRAM zeroed: the core keeps it from one console to the next in
    the same process, and the next test's title would find these games."""
    sess.console.write_sram(0, bytes(len(sess.console.sram())))


def join_the_campers(sess):
    """From the camp's landing, Wren and then Bartholomew talked to, and
    their boxes closed —Wren's two: she joins, and hands over her spare
    gear—: the party is the Hero, Wren and Bartholomew."""
    for direction in ("left", "up"):
        sess.walk_until_blocked(direction)
        for _ in range(INSIST):
            sess.press("a")
            if sess.running_a_page():
                break
        close_the_boxes(sess)


def close_the_boxes(sess, limit=600):
    """Each box of the running page closed with A, until the player has
    control."""
    for _ in range(limit):
        if sess.has_control():
            return
        if sess.box_up():
            sess.press("a")
        else:
            sess.run(1)
    raise AssertionError("%d ticks and the page still runs" % limit)


def menu_row(sess, command):
    """The pause menu's row of `command` —`MENU_SAVE`, `MENU_END`—, with
    the menu open: the custom menus' options go between Equip and Save
    while their condition holds, so the row is the one whose command it is
    in `CM_ROW_CMD`, which the menu writes when it opens."""
    number = sess.symbol(command)
    if not sess.symbol("CM_MENUS"):
        return number
    rows = sess.console.ram(sess._ram("CM_ROW_CMD"), sess.byte("CM_ROWS"))
    assert number in rows, "the pause menu has no row for %s" % command
    return list(rows).index(number)


def save_through_the_menu(sess, slot=0):
    """Saves like the player, with the pause menu: B opens it, the cursor
    goes down to Save, `slot` is chosen on the slot screen, and B closes
    the menu. The hero needs to have control."""
    for _ in range(INSIST):
        tap(sess, "b")
        if screen_opened(sess):
            break
    sess.screen_up()
    cursor_to(sess, menu_row(sess, "MENU_SAVE"), "pause menu")
    tap(sess, "a")
    sess.console.run(TITLE_HEADROOM)
    cursor_to(sess, slot, "slot screen")
    tap(sess, "a")
    sess.console.run(TITLE_HEADROOM)
    for _ in range(INSIST):
        tap(sess, "b")
        if in_game(sess):
            break
    sess.until_control()


def talk(sess, direction):
    """Walks `direction` until something stops the hero, and A on it, in
    frames: the shop opens a screen with no ticks."""
    sess.walk_until_blocked(direction)
    for _ in range(INSIST):
        tap(sess, "a")
        for _ in range(30):
            sess.console.run(1)
            if sess.running_a_page() or sess.byte("menu_open"):
                return


def with_the_stores(core, campers=False):
    """At the camp with the barrel opened: one of every item, and 500 G.
    The barrel is below the landing. With `campers`, Wren and Bartholomew
    joined first, and the Way Home and the guide back to the landing."""
    sess = boot(core)
    to_the_camp(sess)
    if campers:
        join_the_campers(sess)
        go_home(sess)
        to_the_camp(sess)
    talk(sess, "down")
    sess.until("the box", sess.box_up, 300)
    sess.press("a")
    sess.until_control()
    return sess


def open_the_pause_menu(sess):
    for _ in range(INSIST):
        tap(sess, "b")
        if screen_opened(sess):
            break
    sess.screen_up()


def step(sess, direction, cells=1, limit=60):
    """`cells` steps `direction`, each until the hero stands on the next
    cell."""
    for _ in range(cells):
        before = sess.cell()
        for _ in range(limit):
            sess.advance(direction)
            if sess.cell() != before:
                break
        else:
            raise AssertionError("the hero did not step %s from %s"
                                 % (direction, before))
    for _ in range(limit):
        if not sess.byte("step_left"):
            break
        sess.advance()


# The fire-eater's tricks, left of below the landing.
SMALL_TRICK, BIG_FINISH, SMOKE = 0, 1, 2


def the_fire_eater(sess, trick, direction="left"):
    """From below the landing, left to the fire-eater —or `direction` from
    elsewhere—, his question
    answered with `trick` and its box closed: the small one takes 57 HP
    from everyone, the big finish knocks Bartholomew out, the smoke poisons the
    party."""
    talk(sess, direction)
    # His question and its three answers fit one box: the choice is in it.
    choose(sess, trick)
    close_the_boxes(sess)


def the_whole_camp(core, *tricks):
    """The campers, the barrel, the medicine chest, Ossie, and Pim in the
    Hero's place —a party of four, RM2k's most: Wren, Bartholomew, Ossie
    and Pim—, and then the fire-eater's `tricks`, in order. The hero ends
    above the fire-eater."""
    sess = with_the_stores(core, campers=True)
    step(sess, "up", 3)                 # beside the pedlar
    talk(sess, "left")                  # the medicine chest
    close_the_boxes(sess)
    step(sess, "down")
    talk(sess, "right")                 # Ossie
    close_the_boxes(sess)
    talk(sess, "left")                  # Pim
    close_the_boxes(sess)
    assert list(sess.party()) == [11, 12, 15, 16], sess.party()
    for trick in tricks:                # the fire-eater, below Pim's cell
        the_fire_eater(sess, trick, "down")
    return sess
