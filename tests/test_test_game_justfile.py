"""The recipes that run pytest hand it what they were given: the root's
`just test` and `just test-game`, and the test game's `just test`.

just interpolates a variadic parameter joining its arguments with spaces and
no quotes, so `{{args}}` split `-k "a or b"` into three words, and pytest
answered "file or directory not found: or". And the test game's recipe
always passed `tests`, so a file given to it was collected on top of the
whole suite: `just test-game tests/test_x.py` ran every case. And the test
game's runs in as many processes as `PROCESSES` says, or in series. These run
each recipe without its dependencies —nothing is built— against a `pytest`,
and a `just`, of their own on the PATH, which write down the arguments they
received.
"""

import json
import os
import re
import subprocess
import sys

import pytest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def _fake(tmp_path, name):
    """A `name` first on the PATH that writes its arguments to a file, and
    that file."""
    received = tmp_path / f"{name}.json"
    fake = tmp_path / "bin" / name
    fake.parent.mkdir(exist_ok=True)
    fake.write_text(
        f"#!{sys.executable}\n"
        "import json, sys\n"
        f"json.dump(sys.argv[1:], open({str(received)!r}, 'w'))\n")
    fake.chmod(0o755)
    return received


def _just(tmp_path, *args, cwd=ROOT, processes="3"):
    """The real `just`, by its path, with the fakes first on the PATH, on a
    copy of `cwd`'s justfile whose recipes have no dependencies, run in
    `cwd`. Not `just --no-deps`: CI's Ubuntu packages a `just` older than
    that flag (1.21)."""
    just = subprocess.run(["sh", "-c", "command -v just"], capture_output=True,
                          text=True, check=True).stdout.strip()
    with open(os.path.join(cwd, "justfile")) as f:
        text = f.read()
    # A recipe's line is `name args: deps`; an assignment's `:=` is left be.
    text = re.sub(r"^(\S[^:=\n]*):(?!=).*$", r"\1:", text, flags=re.M)
    justfile = tmp_path / "justfile"
    justfile.write_text(text)
    env = dict(os.environ, PROCESSES=processes,
               PATH=f"{tmp_path / 'bin'}{os.pathsep}{os.environ['PATH']}")
    subprocess.run([just, "--justfile", str(justfile),
                    "--working-directory", cwd, *args],
                   cwd=cwd, env=env, check=True, capture_output=True)


# What the test game's recipe puts before what it is given, with the
# `PROCESSES=3` of `_just`.
PARALLEL = ["-n", "3", "--dist", "worksteal"]


def test_a_file_narrows_the_test_game_s_run(tmp_path):
    received = _fake(tmp_path, "pytest")
    args = ["tests/test_retro.py", "-k", "bsnes or snes9x"]
    _just(tmp_path, "test", *args, cwd=os.path.join(ROOT, "test-game"))
    assert json.loads(received.read_text()) == [*PARALLEL, *args]


def test_a_test_id_narrows_the_test_game_s_run(tmp_path):
    received = _fake(tmp_path, "pytest")
    args = ["tests/test_retro.py::test_a_frame_nobody_looks_at_is_not_drawn[bsnes]"]
    _just(tmp_path, "test", *args, cwd=os.path.join(ROOT, "test-game"))
    assert json.loads(received.read_text()) == [*PARALLEL, *args]


def test_without_a_path_the_test_game_runs_every_case(tmp_path):
    received = _fake(tmp_path, "pytest")
    args = ["-rfEs", "-k", "timer and not battle"]
    _just(tmp_path, "test", *args, cwd=os.path.join(ROOT, "test-game"))
    assert json.loads(received.read_text()) == [*PARALLEL, "tests", *args]


def test_zero_processes_is_in_series(tmp_path):
    received = _fake(tmp_path, "pytest")
    _just(tmp_path, "test", "--pdb", cwd=os.path.join(ROOT, "test-game"),
          processes="0")
    assert json.loads(received.read_text()) == ["tests", "--pdb"]


def test_a_processes_given_by_hand_comes_last(tmp_path):
    """pytest takes the last `-n`, so the one given by hand wins."""
    received = _fake(tmp_path, "pytest")
    _just(tmp_path, "test", "-n", "2", cwd=os.path.join(ROOT, "test-game"))
    assert json.loads(received.read_text()) == [
        *PARALLEL, "tests", "-n", "2"]


def test_without_xdist_it_stops_and_says_so(tmp_path):
    fake = tmp_path / "bin" / "pytest"
    fake.parent.mkdir()
    fake.write_text("#!/bin/sh\n"
                    "echo \"ModuleNotFoundError: No module named 'xdist'\"\n"
                    "exit 1\n")
    fake.chmod(0o755)
    with pytest.raises(subprocess.CalledProcessError) as stopped:
        _just(tmp_path, "_xdist", cwd=os.path.join(ROOT, "test-game"))
    assert b"pip install -r requirements.txt" in stopped.value.stderr
    _just(tmp_path, "_xdist", cwd=os.path.join(ROOT, "test-game"),
          processes="0")


def test_the_root_hands_the_test_game_each_argument_whole(tmp_path):
    received = _fake(tmp_path, "just")
    args = ["tests/test_retro.py", "-k", "bsnes or snes9x"]
    _just(tmp_path, "test-game", *args)
    assert json.loads(received.read_text()) == [
        "-f", "test-game/justfile", "test", *args]


def test_the_root_s_test_hands_pytest_each_argument_whole(tmp_path):
    received = _fake(tmp_path, "pytest")
    args = ["tests/test_layers.py", "-k", "layers or names"]
    _just(tmp_path, "test", *args)
    assert json.loads(received.read_text()) == args
