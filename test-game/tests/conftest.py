"""What every test of the test game shares: the game, and the two cores.

The harness is the tools' generic one, `rm2k-snes/harness/`, which
`pytest.ini` puts on the path; what is the test game's is said here, once:
where it is, and where its goldens are. What its last build left, the
harness reads from `build/advocate.json`.
"""

import os

import pytest

from rm2k_snes_harness import BSNES, SNES9X, Game, require, use

TESTS = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(TESTS)


# The captures that came out red go to `snapshots/`, to look at them: not
# versioned.
use(Game(ROOT, goldens=os.path.join(TESTS, "golden"),
         snapshots=os.path.join(TESTS, "snapshots")))


@pytest.fixture(params=[SNES9X, BSNES], ids=["snes9x", "bsnes"])
def core(request):
    """snes9x, which the goldens are taken with, and bsnes, which starts
    with WRAM full of garbage: a red only in bsnes is memory nobody
    initialised."""
    return require(request.param)


def pytest_collection_modifyitems(items):
    """The cases marked `long` go first. With several processes whoever gets
    one late ends the run alone, with the rest waiting for it."""
    items.sort(key=lambda item: item.get_closest_marker("long") is None)
