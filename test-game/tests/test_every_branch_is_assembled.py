"""Every branch of the runtime is assembled by some cartridge of the test
game, so that `just lint` reads it and a build that breaks it is red here.

The runtime is one assembly full of `.if`s and `.ifdef`s: on a flag —the
debug screen, the vblank probe— or on what the converter found in the game
—a painted map, a list of windows—. Goombario sees only what was assembled,
and which cartridge assembles what is spread over `advocate.toml`. No single
one can carry it all: the code banks do not hold it, which is why `lint` and
`lint-debug` are two since 2026-12-23. So what is asked is of all of them
together: the arms of every conditional in the source, and the lines that
put bytes in some cartridge, which `ca65` leaves in each `.dbg`.

What no cartridge of the test game assembles is in `NOT_HERE`, with why. One
of those that some cartridge does assemble now is red too: it no longer
says anything.
"""

import os
import re

from rm2k_snes_harness import cartridge, listing

# Zounds has the sandstorm, and A Blurred Line the shadow.
SAND = "`WeatherEffects` type 4, a sandstorm, which the test game has not"
SHADOW = "`[graphics] shadow_pictures`, which the test game's project names none of"
# The side of a game that has none of it: every cartridge here has some.
NONE = "a game with no "
PAST_16_MB = "more than 16 MB of what the ROM does not hold, in the `.msu`"
# Two things some cartridge has each, and none has both.
BOTH = "a cartridge with both: "

# {(file, condition): why}. A branch inside one that is not assembled is not
# asked about.
NOT_HERE = {
    ("boot.s", ".ifdef sand_table"): SAND,
    ("character_flash.s", ".ifdef sand_table"): SAND,
    ("oam.s", ".ifdef sand_table"): SAND,
    ("rain.s", ".ifdef sand_table"): SAND,
    ("sandstorm.s", ".ifdef sand_table"): SAND,
    ("tint.s", ".ifdef sand_table"): SAND,
    ("tint_nothing.s", ".ifdef sand_table"): SAND,
    ("enter_map.s", ".ifdef SHADOW_PICTURES"): SHADOW,
    ("load_graphics.s", ".ifdef SHADOW_PICTURES"): SHADOW,
    ("picture.s", ".ifdef SHADOW_PICTURES"): SHADOW,
    ("picture_far.s", ".ifdef SHADOW_PICTURES"): SHADOW,
    ("shadow.s", ".ifdef SHADOW_PICTURES"): SHADOW,
    ("vblank.s", ".ifdef SHADOW_PICTURES"): SHADOW,
    ("actor_faces.s", ".else of .if ::FACE_ACTORS_N > 0"):
        NONE + "`ChangeActorFace`",
    ("actor_names.s", ".else of .if ::NAME_SLOTS > 0"):
        NONE + "`ChangeActorName` nor `EnterHeroName`",
    ("actor_names.s", ".else of .if ::NAME_ESCAPES"):
        NONE + "escape code in an actor's name, and a message that writes one",
    ("battle_face.s", ".else of .if ::MESSAGE_FACES > 0"):
        NONE + "face in a message",
    ("common_events.s", ".if ::COMPAR_N = 0"):
        NONE + "parallel common event",
    ("debug_screen.s", ".if ::MSU_SPILL_SHIFT > 0"): PAST_16_MB,
    ("decompress.s", ".if ::MSU_SPILL_SHIFT > 0"): PAST_16_MB,
    ("game_over.s", ".if ::GAME_OVER_TILES = 0"):
        NONE + "game-over picture",
    ("messages.s", ".if ::WINDOW_SYSTEMS > 1"):
        BOTH + "a window over one colour and a `ChangeSystemGraphics`",
    ("phasing.s", ".else of .if ::DEBUG_SCREEN"):
        "phasing without the debug screen, which a port may ask for",
    ("show_window.s", ".if ::MESSAGE_FRAMES > 0"):
        BOTH + "a `ShowWindow` and a frame of pictures around the messages",
    ("status_screen.s", ".if ::ST_HAS_CLASS"):
        "an RPG Maker 2003 game, whose actors have a class, as Zounds",
    ("vblank.s", ".ifdef SCREEN_HOLES"):
        BOTH + "a `ShowWindow` and a hole in the black",
}

# What puts bytes: an instruction, a data directive or a macro. An equate,
# an `.assert` or a label alone does not, and neither says an arm was read.
DATA = re.compile(r"\.(byte|word|dword|addr|faraddr|dbyt|res|incbin|asciiz)\b", re.I)
NAME = re.compile(r"[A-Za-z_]\w*")


def code(line):
    """The line without its comment nor its label."""
    out, quote = "", None
    for c in line:
        if quote:
            quote = None if c == quote else quote
        elif c in "\"'":
            quote = c
        elif c == ";":
            break
        out += c
    return re.sub(r"^\s*(@?\w+)?:(?!=)", "", out).strip()


def emits(text):
    if text.startswith("."):
        return bool(DATA.match(text))
    return bool(NAME.match(text)) and not re.match(r"\w+\s*(:?=|\.set\b)", text)


class Arm:
    """One side of a conditional: where it starts, what it asks, the lines
    of its own that put bytes, and the arm it is inside of."""

    def __init__(self, file, line, condition, inside):
        self.file, self.line = file, line
        self.condition, self.inside = condition, inside
        self.lines, self.arms = [], []
        if inside:
            inside.arms.append(self)

    def all_lines(self):
        return self.lines + [n for a in self.arms for n in a.all_lines()]


def arms_of(name, text):
    """The arms of a source file, macros' bodies aside: their lines are the
    caller's."""
    out, stack, macro = [], [], False
    for n, line in enumerate(text.splitlines(), 1):
        text = code(line)
        word = text.split(None, 1)[0].lower() if text else ""
        if word in (".macro", ".mac"):
            macro = True
        elif word in (".endmacro", ".endmac"):
            macro = False
        elif macro:
            continue
        elif word.startswith(".if"):
            stack.append(Arm(name, n, " ".join(text.split()),
                             stack[-1] if stack else None))
            out.append(stack[-1])
        elif word in (".else", ".elseif"):
            before = stack.pop()
            asked = before.condition.split(" of ")[-1]
            stack.append(Arm(name, n, " ".join(text.split()) + " of " + asked,
                             before.inside))
            out.append(stack[-1])
        elif word == ".endif":
            stack.pop()
        elif stack and emits(text):
            stack[-1].lines.append(n)
    assert not stack and not macro, "%s: a conditional is not closed" % name
    return out


def assembled(dbg):
    """{(file, line)} of the runtime's lines that put bytes, from a `.dbg`:
    its `line` records with a span. Files go by their name: the runtime is
    one directory."""
    files, lines = {}, set()
    with open(dbg, errors="replace") as records:
        for record in records:
            if record.startswith("file\t"):
                number = re.search(r"\bid=(\d+)", record).group(1)
                path = re.search(r'name="([^"]*)"', record).group(1)
                if "runtime/" in path:
                    files[number] = os.path.basename(path)
            elif record.startswith("line\t") and ",span=" in record:
                file = re.search(r"\bfile=(\d+)", record).group(1)
                line = re.search(r"\bline=(\d+)", record).group(1)
                lines.add((file, int(line)))
    return {(files[f], n) for f, n in lines if f in files}


def not_assembled(arms, seen):
    """The arms that put bytes in the source and in no cartridge, the
    outermost alone."""
    def read(arm):
        return any((arm.file, n) in seen for n in arm.all_lines())
    return [a for a in arms if a.all_lines() and not read(a)
            and (a.inside is None or read(a.inside))]


def test_every_branch_is_assembled_by_some_cartridge():
    built = listing()
    arms = []
    for name in sorted(os.listdir(built["runtime"])):
        if name.endswith(".s"):
            with open(os.path.join(built["runtime"], name)) as file:
                arms += arms_of(name, file.read())
    assert len(arms) > 100, "the runtime's conditionals were not read"
    seen = set()
    for c in built["cartridges"]:
        # `cartridge`, which refuses a stale one.
        lines = assembled(cartridge(c["name"]).rom + ".dbg")
        assert len(lines) > 1000, "%s: its `.dbg` was not read" % c["name"]
        seen |= lines
    missing = not_assembled(arms, seen)
    unknown = [a for a in missing if (a.file, a.condition) not in NOT_HERE]
    assert not unknown, (
        "no cartridge of the test game assembles these, so `just lint` does "
        "not read them:\n" + "\n".join(
            "  runtime/%s:%d: %s" % (a.file, a.line, a.condition)
            for a in unknown))
    idle = set(NOT_HERE) - {(a.file, a.condition) for a in missing}
    assert not idle, "`NOT_HERE` names what some cartridge assembles: %s" % sorted(idle)


def test_what_is_read_of_a_source():
    """The reading itself, on a source of its own: nested arms, an `.else`,
    an equate that puts no bytes, a macro's body and a `;` in a string."""
    arms = arms_of("toy.s", '\n'.join((
        ".if A = 1",            # 1
        "    N = 3",            # 2: an equate
        ".ifdef B",             # 3
        "here: lda #0 ; .endif",  # 4
        ".else",                # 5
        '    .byte ";"',        # 6
        ".endif",               # 7
        ".endif",               # 8
        ".macro M",             # 9
        ".if A = 2",            # 10
        ".endif",               # 11
        ".endmacro",            # 12
        ".ifndef C",            # 13
        "M = 1",                # 14
        ".endif")))             # 15
    assert [(a.line, a.condition, a.lines) for a in arms] == [
        (1, ".if A = 1", []), (3, ".ifdef B", [4]),
        (5, ".else of .ifdef B", [6]), (13, ".ifndef C", [])]
    # The arm around the one that is read counts as read.
    assert [a.line for a in not_assembled(arms, {("toy.s", 4)})] == [5]
    # And with nothing read, the outermost alone.
    assert [a.line for a in not_assembled(arms, set())] == [1]
