"""A troop page's flash and tint, and the battle a page ends.

`FlashScreen` and `TintScreen` belong to `Game_Screen` and not to the map,
so in RM2k the ones in a troop page go to the battle: `Spriteset_Battle`
gives the screen's tone to the background and the battlers, and its
`Screen` draws the flash over them and **under the windows**. The ROM does
the same palette transformation as on the map, over the scene's —see
`battle_tone.s`—, and the windows and the text stay as they are.

Two of the annex's fighters:

* **the Carver** calls the Grove, troop 16, with its switch on: its page
  says Kael carves a glyph, flashes the screen the barbs' colour for half a
  second and waits for it, says the barbs grow, and gives the Ogre the
  Barbs —what that does, `test_battle_conditions.py`—;
* **the Captain** tints the annex black and calls troop 17, a Statue: its
  turn 0 page brings the tint back to neutral, and the turn 10 one says he
  is too strong, tints black and ends the battle with `TerminateBattle`: no
  victory, and the fighter's page goes on after the `EnemyEncounter`.

**What is expected comes from the database**: the flash's colour, strength
and tenths, the tint, and on which turn each page runs. They were A
Blurred Line's `test_battle_flash_golden.py`, at its Giant and its agency's
captain, with test pages and the party's HP written to RAM, until
2026-11-30.
"""

from rm2k_snes_harness import golden

from battle import (Fight, exp_and_level, talk, to_the_annex,
                    until_the_battle)
from play import boot
import rules

KAEL = 7
CARVER, CAPTAIN = 26, 28
GROVE, CAPTAIN_TROOP = 16, 17
S_CARVE, S_WENT_ON = 1365, 1366
FRAMES_PER_TENTH = 6


def grove_page():
    (page,) = [p for p in rules.section("troops")[GROVE]["pages"]
               if p["condition"]["switch_a_id"] == S_CARVE]
    return page


def the_flash_command():
    """(r, g, b, strength, tenths, wait) of the Grove's `FlashScreen`."""
    (flash,) = [c for c in grove_page()["event_commands"]
                if c["code"] == "FlashScreen"]
    return tuple(flash["parameters"])


def captain_pages():
    pages = rules.section("troops")[CAPTAIN_TROOP]["pages"]
    start = [p for p in pages if (p["condition"]["turn_a"],
                                  p["condition"]["turn_b"]) == (0, 0)][0]
    end = [p for p in pages if any(c["code"] == "TerminateBattle"
                                   for c in p["event_commands"])][0]
    return start, end


def test_the_pages_are_what_they_say():
    r, g, b, strength, tenths, wait = the_flash_command()
    assert (strength, wait) == (31, 1) and tenths > 0
    start, end = captain_pages()
    assert [c["parameters"][:4] for c in start["event_commands"]
            if c["code"] == "TintScreen"] == [[100, 100, 100, 100]]
    assert (end["condition"]["turn_a"], end["condition"]["turn_b"]) == (0, 10)
    codes = [c["code"] for c in end["event_commands"]]
    assert codes[-2:] == ["TintScreen", "TerminateBattle"]
    assert end["event_commands"][-2]["parameters"][:3] == [0, 0, 0]


# --- the screen, at 15 bits ------------------------------------------------------

def strips(sess):
    """(scene, below): the screen's pixels at 15 bits, above and below the
    scene's edge."""
    height = sess.symbol("SCENE_HEIGHT")
    img = sess.image().convert("RGB")
    w, _ = img.size
    px = [(r >> 3, g >> 3, b >> 3) for r, g, b in img.getdata()]
    return px[:height * w], px[height * w:]


def at(core, x):
    sess = boot(core)
    to_the_annex(sess)
    talk(sess, x)
    until_the_battle(sess)
    return sess, Fight(sess)


def until_the_message(sess, f, limit=600):
    for _ in range(limit):
        if f.mode() == "PAGE" and \
                f.word(sess.symbol("BA_PAGE_MSG")) != 0xFFFF:
            sess.console.run(10)          # let it finish being written
            return
        sess.console.run(1)
    raise AssertionError("the page did not show its message")


def the_flash(core, limit=400):
    """A on the page's first box and frames until the flash goes out: the
    scene from before; per frame from the first in which the ROM has it on,
    `(level, scene, below, message)`; and the scene of the frame after."""
    sess, f = at(core, CARVER)
    until_the_message(sess, f)
    before, _ = strips(sess)
    frames = []
    for n in range(limit):
        sess.console.hold(*(("a",) if n < 2 else ()))
        sess.console.run(1)
        level = sess.word("flash_level")
        if level or frames:
            scene, below = strips(sess)
            frames.append((level, scene, below,
                           f.word(sess.symbol("BA_PAGE_MSG"))))
        if frames and not level:
            sess.console.run(1)
            return sess, f, before, frames, strips(sess)[0]
    raise AssertionError("there was no flash")


def test_the_flash_is_the_scenes_and_not_the_windows(core):
    """While it lasts, each pixel of the scene gets closer to the flash's
    colour —none moves away, in any channel— and at the strongest almost all
    change; the strip below does not change. When it ends, the scene is
    exactly the one from before."""
    r, g, b, *_ = the_flash_command()
    _, _, before, frames, after = the_flash(core)
    assert after == before, "the scene did not go back to its colours"
    _, strong, _, _ = frames[1]
    changed = sum(1 for a, d in zip(before, strong) if a != d)
    assert changed > 0.95 * len(before), (
        "in the strongest frame %d of %d scene pixels changed"
        % (changed, len(before)))
    for k, (_, scene, _, _) in enumerate(frames):
        for a, d in zip(before, scene):
            assert all(abs(x - c) <= abs(y - c)
                       for x, y, c in zip(d, a, (r, g, b))), (
                "frame %d: a pixel moved away from the flash, %r to %r"
                % (k, a, d))
    belows = [below for _, _, below, _ in frames[3:]]
    assert all(a == belows[0] for a in belows), \
        "the flash touched the windows or the text"


def test_the_flash_lasts_what_the_page_says(core):
    """The database's tenths, at six frames each: it drops `level / frames
    left` per frame —`Flash::Update`, as on the map—, so it reaches zero in
    that many steps, the first in the page's own frame. And the page waits
    for it: the next box only once it went out."""
    *_, strength, tenths, _ = the_flash_command()
    steps = tenths * FRAMES_PER_TENTH
    _, _, _, frames, _ = the_flash(core)
    levels = [level for level, _, _, _ in frames if level]
    steps_seen = sorted(set(levels), reverse=True)
    assert steps_seen[0] == strength * 256 - strength * 256 // steps, levels
    assert len(steps_seen) == steps - 1, levels
    assert all(a >= b for a, b in zip(levels, levels[1:])), levels
    assert all(message == 0xFFFF for level, _, _, message in frames
               if level), "the next box came out before the wait ended"


def test_the_carving_goes_on_to_the_end(core):
    sess, f, *_ = the_flash(core)
    for n in range(2000):
        if f.mode() == "COMMAND":
            break
        sess.console.hold(*(("a",) if n % 6 < 2 else ()))
        sess.console.run(1)
    assert f.mode() == "COMMAND"
    assert not f.switch(S_CARVE)


def test_the_flash_golden(core):
    """`battle-carve-flash-1` and `-15`: the first frame the flash is seen,
    and the middle; counted by level, not by frame."""
    sess, f = at(core, CARVER)
    until_the_message(sess, f)
    seen, previous = 0, None
    for n in range(400):
        sess.console.hold(*(("a",) if n < 2 else ()))
        sess.console.run(1)
        level = sess.word("flash_level")
        if (level or seen) and level != previous:
            seen += 1
        previous = level
        if seen == 2:
            golden("battle-carve-flash-1", sess.image(), core)
        if seen == 16:
            golden("battle-carve-flash-15", sess.image(), core)
            return
    raise AssertionError("there was no flash")


# --- the Captain ---------------------------------------------------------------------

def blacks(pixels):
    return sum(1 for p in pixels if p == (0, 0, 0))


def test_the_captain_ends_the_battle_and_the_page_goes_on(core):
    """The annex tinted black and the battle: the turn 0 page brings the
    tint back before the scene is seen. The team defends against a Statue
    that only defends until turn 10: the page speaks, tints the scene black
    and ends the battle. **No victory screen**, RM2k's `Abort`, no
    experience, and the fighter's page goes on after the `EnemyEncounter`,
    with the map black as the page left it."""
    sess, f = at(core, CAPTAIN)
    exp_before = exp_and_level(sess, KAEL)
    f.wait("COMMAND")
    s = f.s
    assert sess.byte("tint_r") == 100, "the turn 0 page did not bring the tint back"
    scene, _ = strips(sess)
    assert blacks(scene) < len(scene) // 4
    spoke = black = None
    for turn in range(1, 12):
        if not f.is_open() or f.mode() != "COMMAND":
            break
        for _ in range(3):
            if f.mode() == "COMMAND":
                f.give_command(("defend",))
        for n in range(3000):
            if not f.is_open() or f.mode() in ("COMMAND", "ABORT"):
                break
            if spoke and black is None and sess.byte("tint_r") == 0:
                # One frame, for the vblank to upload it. The tint fades
                # since 2026-12-04, and its last step lands on the frame the
                # page's wait ends, as in RM2k, so by then the page may have
                # gone on to the abort; the scene is still up either way.
                sess.console.run(1)
                assert f.mode() in ("PAGE", "ABORT")
                black, _ = strips(sess)
                continue
            if (f.mode() == "PAGE" and f.word(s["BA_PAGE_MSG"]) != 0xFFFF
                    and f.word(s["BA_TURN"]) == 10 and spoke is None):
                spoke = turn
                sess.console.run(10)
                scene, _ = strips(sess)
                assert blacks(scene) < len(scene) // 4
            sess.console.hold(*(("a",) if n % 6 < 2 else ()))
            sess.console.run(1)
        if f.mode() == "ABORT" or not f.is_open():
            break
    assert spoke == 10, "the turn 10 page did not speak (it spoke on %r)" % spoke
    assert black is not None, "the page did not tint black"
    assert blacks(black) == len(black), "the scene did not end up black"
    assert f.mode() == "ABORT", "the battle ended some other way: %r" % f.mode()
    assert f.byte("BA_RESULT") == s["BA_ABORT_R"]
    f.close()
    for _ in range(300):
        if f.switch(S_WENT_ON):
            break
        sess.console.run(1)
    assert f.switch(S_WENT_ON), \
        "the fighter's page did not go on after the EnemyEncounter"
    assert exp_and_level(sess, KAEL) == exp_before, \
        "the aborted battle gave experience"
    assert sess.byte("tint_r") == 0, \
        "the map did not stay black, as the page left it"
