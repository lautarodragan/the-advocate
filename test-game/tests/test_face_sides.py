"""A face's side changes, and its cells in the window's tilemap go up
inside the vblank even when the box's line went up as late as it may.

A box with a face says palette 1 in the 36 cells of the face's side, in
both planes of the window's tilemap, and the next box that has the face on
the other side, or none, puts them back to palette 0: 72 words, which
`msg_face_vblank` writes in the vblank of one of the box's lines, after
that line's 1920 bytes (`runtime/message_face.s`). On 2026-12-08 taro sent
a Mesen2 state of Vampires Dawn's execution, map 57, where the Mayor's box
had six black tiles on its last line: the box before had a face on the
left, and the clearing of its cells wrote five of its twelve rows and lost
the other seven, which the console and Mesen2 drop past the vblank's end.
snes9x takes them, so no golden saw it. Measured on that state in Mesen2:
the line's upload read line 235, the face's cells started on 248 and took
nine lines, and `upload_line` let a line start up to 246. See
`tasks/vampires-dawn-the-execution-s-message-has-black-letters.md` in
the-advocate-work.

**The scene**, the probe cartridge's case `face-sides`: a box with a face
on the left, one with it on the right —the left side cleared, the right
one set— and one without —the right side cleared—.

**What it asks**, on the `test-vblank` cartridge, built with
`--vblank-probe`, on snes9x and bsnes, with the probe's `VBLANK_STALL`
holding `flush_video` until each of `STALLS` before the window's work, so
that the box's lines go up on the latest lines `upload_line` allows: that
every frame's window writes —`VBLANK_WRITES_LINE`, the face's cells
included, since `flush_video` notes the line after `upload_line`— end
`MARGIN` lines before the vblank's last. A frame the ceiling put in forced
blank is not counted: there every write lands. And that the three boxes
come up, the ceiling or not.

**Red before the fix**, on the-advocate's `916dfa94`: on snes9x and bsnes,
with the stall at 238 to 244 the face's steps ended on the screen's lines
0 to 6, two frames a box; at 236 on line 260; and on bsnes even with no
stall, on 259.

What it does not cover: the console's timing, only the emulators', with
`MARGIN` lines for the difference; and a face's step after a line whose
window has no background, which a face does not allow (see
`msg_face_begin`).
"""

import pytest

from rm2k_snes_harness import MESSAGE_SHOWN, Session

PROBE = "test-vblank"
BOXES = 3
VBLANK_LAST = 261           # NTSC's last line
MARGIN = 3                  # `VBLANK_WRITES_END`'s, in runtime/far_ram.s
# No stall, and stalls that bring the line's upload to the last lines it
# may start on, `LINE_LATEST` (246) and the face's own, below it.
STALLS = [0, 236, 238, 240, 242, 244]


@pytest.mark.parametrize("stall", STALLS)
def test_the_face_cells_go_up_inside_the_vblank(core, stall):
    sess = Session(core, case="face-sides", on=PROBE)
    sess.put_word("VBLANK_STALL", stall)
    ends = []
    run = sess.console.run

    def put(name, value):
        sess.console.write_ram(sess._ram(name), [value & 0xFF, value >> 8])

    def probed(frames=1, draw=True):
        for _ in range(frames):
            put("VBLANK_WRITES_LINE", 0)
            forced = sess.word("VBLANK_FORCED_N")
            run(1, draw=draw)
            wrote = sess.word("VBLANK_WRITES_LINE")
            if wrote and sess.word("VBLANK_FORCED_N") == forced:
                ends.append(wrote)

    sess.console.run = probed
    for k in range(BOXES):
        sess.until("box %d whole on screen" % k,
                   lambda: sess.byte("msg_open")
                   and sess.byte("msg_state") == MESSAGE_SHOWN
                   and not sess.byte("msg_upload"), 900)
        for _ in range(10):
            sess.advance()
        sess.press("a")
    sess.until("the boxes over", sess.has_control, 900)

    assert ends, "no frame wrote anything: is the probe on?"
    past = [line - VBLANK_LAST - 1 for line in ends if line > VBLANK_LAST]
    assert not past, (
        "%d frames wrote the window's tilemap or its lines on the screen's "
        "lines, which the console loses: as far as line %d"
        % (len(past), max(past)))
    worst = max(ends)
    assert worst <= VBLANK_LAST - MARGIN, (
        "a window write ended on line %d, past %d: fewer than %d lines to "
        "spare" % (worst, VBLANK_LAST - MARGIN, MARGIN))
