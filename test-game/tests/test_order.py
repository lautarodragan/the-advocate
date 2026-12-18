"""The harness puts a suite's long tests at the head of what each process
starts with: `order.py`, in `rm2k_snes_harness`."""

from types import SimpleNamespace

import pytest

from rm2k_snes_harness import order


class Item(str):
    def get_closest_marker(self, name):
        return self.startswith(name) or None


def ordered(names, processes=None):
    config = (SimpleNamespace(workerinput={"workercount": processes})
              if processes else SimpleNamespace())
    items = [Item(n) for n in names]
    order.long_first(config, items)
    return items


def test_in_series_they_are_the_first():
    assert ordered(["a", "long-1", "b", "long-2"]) == ["long-1", "long-2", "a", "b"]


def test_each_process_begins_with_its_share():
    """Eleven tests for three processes: xdist gives them 3, 4 and 4."""
    items = ordered(list("abcdefg") + ["long-1", "long-2", "long-3", "long-4"], 3)
    assert items == ["long-1", "long-4", "a", "long-2", "b", "c", "d",
                     "long-3", "e", "f", "g"]


@pytest.mark.parametrize("processes", (1, 2, 8, 16))
@pytest.mark.parametrize("long", (0, 1, 5, 12))
def test_nothing_is_lost(processes, long):
    names = ["long-%d" % k for k in range(long)] + ["t%d" % k for k in range(12 - long)]
    assert sorted(ordered(names, processes)) == sorted(names)
