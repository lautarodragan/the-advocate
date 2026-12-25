"""A message's face that travels in the `.msu` looks the same as from the ROM.

A game that needs the MSU-1 may have its messages' faces there —a face is one
piece of what the bank packing sends when the ROM is short—, and a box that
changes face reads the whole of it into WRAM: `face_from_msu` in
`runtime/message_face.s`. Unterwegs in Düsterburg names 879, a megabyte.

On `test-msu`, where everything that can travel does, against its twin,
`test-msu-rom`, which has the same faces in the ROM: the case
`faces-in-the-msu`, whose faces no battle shows —those stay in the ROM, see
`battle_faces` in rm2k-snes-events—. Its boxes one by one, and **frame by
frame** through the changes of face in a window kept up, which put the 36
tiles up in one vblank.

The WRAM a face is kept in is the screens' text layer's: a screen that opens
writes over it, and then no face is held, or the next box with the last one's
would draw what the screen left.

What it does not cover: how long a seek takes, which is nothing in both cores,
and a `ShowWindow` window up beside a face from the `.msu`.
"""

from rm2k_snes_harness import cartridge, retro

import test_boxes_in_a_row
import test_faces
from play import (
    INSIST,
    close_the_boxes,
    in_game,
    open_the_pause_menu,
    playing,
    run_case,
    tap,
)

MSU = "test-msu"
ROM = "test-msu-rom"
CASE = "faces-in-the-msu"


def _boxes(core, name):
    """The case's boxes, each once whole, and every frame between two boxes
    with the window up from one to the other; and the faces held, with one in
    the `.msu`."""
    sess = playing(core, CASE, on=name, msu=True)
    boxes, between, held = [], [], []
    for k in range(5):
        if k in (0, 4):
            test_faces.shown(sess)
        else:
            frames = test_boxes_in_a_row.frames_to_the_next_box(sess)
            between.append([pixels for pixels, _ in frames])
            test_boxes_in_a_row.shown(sess)
        boxes.append(retro.fifteen_bits(sess.image()))
        if name == MSU:
            held.append(sess.word("FACE_HELD"))
        if k >= 3:
            sess.press("a")
    sess.until("the case over", sess.has_control, 300)
    return boxes, between, held


def test_a_face_from_the_msu_looks_the_same(core):
    boxes, between, held = _boxes(core, MSU)
    symbols = cartridge(MSU).symbols
    first, kept, other, third, again = held
    assert first == kept == again and len({first, other, third}) == 3
    for face in {first, other, third}:
        assert symbols["message_face_%d" % face] >> 16 == symbols[
            "MSU_SPILL_BANK"], "face %d is not in the .msu" % face
    rom = _boxes(core, ROM)
    for k, (a, b) in enumerate(zip(boxes, rom[0])):
        assert a == b, "box %d is not the one with its face in the ROM" % k
    for k, (a, b) in enumerate(zip(between, rom[1])):
        assert len(a) == len(b), (
            "from box %d to the next it takes %d frames, and %d from the ROM"
            % (k, len(a), len(b)))
        distinct = [n for n, (x, y) in enumerate(zip(a, b)) if x != y]
        assert not distinct, (
            "from box %d to the next, frames %s are not the ROM's"
            % (k, distinct))


def test_a_screen_lets_go_of_the_face(core):
    sess = playing(core, CASE, on=MSU, msu=True)
    test_faces.shown(sess)
    first = retro.fifteen_bits(sess.image())
    face = sess.word("FACE_HELD")
    assert not sess.byte("tl_on"), (
        "what a screen left to typeset would go on over the face")
    close_the_boxes(sess)
    # The case ends with the face it started with, so the next box of all
    # with a face would read nothing.
    assert sess.word("FACE_HELD") == face
    open_the_pause_menu(sess)
    sess.choose("a")                    # the items, a screen of text
    sess.console.run(60)
    assert sess.word("FACE_HELD") >= sess.symbol("MESSAGE_FACES"), (
        "the items wrote over the face and it is still held")
    for _ in range(INSIST):
        tap(sess, "b")
        if in_game(sess):
            break
    sess.until("control after the menu", sess.has_control, 300)
    run_case(sess, CASE)
    test_faces.shown(sess)
    assert sess.word("FACE_HELD") == face
    assert retro.fifteen_bits(sess.image()) == first, (
        "after the items the first box does not look as it did")
