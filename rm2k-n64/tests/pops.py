"""pops.py <wav>…: tests/pops.sh's. A pop is a lone jump: the third difference of
the wave far over what it is on both sides, a hundredth of a second each. A
drum is not one: what follows it is as steep. A stick, or a pluck, may be one by
itself; but the engine starts and stops things a hundredth of a second at a time,
so its own are all at the same place of one."""
import sys, wave
import numpy as np
STEP = 320                                            # sound.c's SONG_STEP
BESIDE, ITSELF, TIMES, LEAST = 160, 8, 30, 1000       # samples each side, but for so many; how far over them; and how tall


def pops(path):
    w = wave.open(path); x = np.frombuffer(w.readframes(w.getnframes()), "<i2").reshape(-1, w.getnchannels()).astype(float); found = []
    for side in x.T:
        d = np.abs(np.diff(side, 3)); sums = np.concatenate([[0], np.cumsum(d)]); i = np.arange(BESIDE, len(d) - BESIDE - 1)
        before = (sums[i - ITSELF] - sums[i - BESIDE]) / (BESIDE - ITSELF); after = (sums[i + BESIDE + 1] - sums[i + ITSELF + 1]) / (BESIDE - ITSELF)
        over = d[i] / (np.maximum(before, after) + 20); found += [(int(k), float(over[k - BESIDE])) for k in i[(over > TIMES) & (d[i] > LEAST)]]
    apart = []
    for k, much in sorted(found):
        if not apart or k - apart[-1][0] > BESIDE: apart.append((k, much))
    near = w.getframerate() // 4; alone = [(k, much) for k, much in apart if sum(abs(k - other) < near for other, _ in apart) == 1]   # one after another they are an instrument's: a saw jumps at each turn
    ours = max((sum((k - at + 1) % STEP < 3 for k, _ in alone) for at in range(STEP)), default=0)
    return len(x) / w.getframerate(), [(k / w.getframerate(), much) for k, much in alone], ours


if __name__ == "__main__":
    bad = False
    for path in sys.argv[1:]:
        seconds, found, ours = pops(path); bad |= ours > 2 or seconds < 5
        print("%s: %d pops in %.0f s, %d at the same place of a step %s" % (path, len(found), seconds, ours, ", ".join("%.2f (x%d)" % p for p in found[:12])))
    sys.exit(bad)
