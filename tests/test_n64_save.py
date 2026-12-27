"""The bytes of the Nintendo 64's saved games, `rm2k-n64/src/box.h`, on a PC:
the rest of that engine wants its console, and this is what a game saved by
an older ROM depends on."""

import subprocess
from pathlib import Path

TESTS = Path(__file__).resolve().parent.parent / "rm2k-n64" / "tests"


def test_a_saved_game_is_read_by_its_parts(tmp_path):
    subprocess.run(["cc", "-Wall", "-Wno-unused-function", "-Werror",
                    "-fsanitize=address,undefined", "-o", tmp_path / "box",
                    TESTS / "box.c"], check=True)
    ran = subprocess.run([tmp_path / "box"], capture_output=True, text=True)
    assert ran.stdout == "sound\n", ran.stderr
