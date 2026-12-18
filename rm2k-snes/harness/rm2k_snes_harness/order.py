"""In which order a suite's tests run: the long ones first."""


def long_first(config, items):
    """Puts the tests marked `long` first, for a `pytest_collection_modifyitems`.

    With several processes whoever gets a long one late ends the run alone,
    with the rest waiting for it. And at the head of the list is not first:
    xdist's `worksteal` begins by cutting the list into as many stretches as
    processes, and a stretch of long ones is one process' until another has
    nothing left and takes its end. So each stretch begins with its share of
    them. In a single process, they are just the first.

    Every process sorts its own list, and xdist asks for the same in all."""
    processes = getattr(config, "workerinput", {}).get("workercount", 1)
    long = [i for i in items if i.get_closest_marker("long")]
    rest = iter([i for i in items if not i.get_closest_marker("long")])
    stretches, left = [], len(items)
    for k in range(processes):
        # As `check_schedule` cuts them, in xdist's scheduler.
        size = left // (processes - k)
        left -= size
        stretches.append((size, []))
    for item in long:
        with_room = [s for s in stretches if len(s[1]) < s[0]]
        min(with_room, key=lambda s: len(s[1]))[1].append(item)
    items[:] = [item for size, mine in stretches
                for item in mine + [next(rest) for _ in range(size - len(mine))]]
