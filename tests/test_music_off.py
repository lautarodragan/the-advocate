"""Only `music_start_done` says that the SPC700's stream plays.

`irq_music` lands anywhere in the main code and, with `music_off` at zero,
reads the stream `music` points at. That pointer is not safe to read on its
own: a stream that ended leaves it one byte past its end —`music_frame`'s
`mute`—, and with an MSU-1 track playing it may never have been written. So
`music_off` reaches zero in one place, the one that writes the pointer and
`song_current` in the same breath with interrupts off; everything else
either silences, with a 1, or keeps its answer somewhere else, as the saved
game does in `saved_music_off`.

Until 2026-12-17 the title gave the flag back as the save had it before the
save's song had its stream, and a load could hang.
"""

import glob
import os
import re

RUNTIME = os.path.join(os.path.dirname(os.path.dirname(
    os.path.abspath(__file__))), "runtime")
WRITES = re.compile(
    r"^(st[axyz]|inc|dec|trb|tsb|asl|lsr|rol|ror)\s+(f:|a:)?music_off\b")


def _code(path):
    """(line number, procedure, code) of each line that is not a comment."""
    proc = None
    with open(path, encoding="utf-8") as file:
        for number, line in enumerate(file, 1):
            code = line.split(";")[0].strip()
            if code.startswith(".proc "):
                proc = code.split()[1]
            if code:
                yield number, proc, code


def _writes():
    for path in sorted(glob.glob(os.path.join(RUNTIME, "*.s"))):
        before = ""
        for number, proc, code in _code(path):
            if WRITES.match(code):
                yield (os.path.basename(path), number, proc, before, code)
            before = code


def test_only_the_start_of_a_stream_puts_music_off_at_zero():
    writes = list(_writes())
    assert [w for w in writes if w[2] == "music_start_done"], (
        "`music_start_done` does not write `music_off`: this looks at nothing")
    wrong = ["%s:%d, in %s: %s" % (name, number, proc, code)
             for name, number, proc, before, code in writes
             if not (proc == "music_start_done" and code == "stz music_off")
             and not (code.startswith("sta") and before == "lda #1")]
    assert not wrong, (
        "these write `music_off` without an `lda #1` right before: %s. If it "
        "can be zero, an `irq_music` may read a stream that did not start"
        % "; ".join(wrong))


def test_the_saved_game_does_not_carry_it():
    """`load_game` copies `save_table` over the RAM with the title's stream
    still the one there is."""
    carried = [number for number, _, code
               in _code(os.path.join(RUNTIME, "bank1.s"))
               if re.match(r"\.word\b.*\bmusic_off\b", code)
               and "saved_music_off" not in code]
    assert not carried, (
        "`save_table`, bank1.s:%s, loads `music_off` over the one that "
        "plays" % carried)
