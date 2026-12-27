"""sound.py <out> <song>: tests/sound.sh's. A fortieth of a second at a time, since
the two clocks drift apart, how much of what was heard is not the song."""
import struct, subprocess, sys
import numpy as np
OUT, song = sys.argv[1], "song%03d" % int(sys.argv[2]); RATE = 32006; N = 800


def left(path, rate=RATE): return np.frombuffer(subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-ac", "2", "-ar", str(rate), "-f", "s16le", "-"], capture_output=True, check=True).stdout, "<i2")[::2].astype(float)
def late(x, d): return np.fft.irfft(np.fft.rfft(x) * np.exp(-2j * np.pi * np.fft.rfftfreq(len(x)) * d), len(x))
def alike(x, y): return x @ y / np.sqrt(x @ x * (y @ y) + 1)


def recording(path):
    """A .rec, as the WAV it was cut from: what the cartridge has, with the noise its ADPCM puts, which is not the engine's."""
    b = open(path, "rb").read(); _, rate, sides, _ = struct.unpack(">4sIII", b[:16]); d = b[16:]; per = (1024 - 4 * sides) * 2 // sides + 1; w = OUT + "/out/source.wav"
    open(w, "wb").write(struct.pack("<4sI4s4sIHHIIHHHH4sI", b"RIFF", 40 + len(d), b"WAVE", b"fmt ", 20, 17, sides, rate, rate * 1024 // per, 1024 * 1, 4, 2, per, b"data", len(d)) + d); return left(w), left(w, rate), rate


heard = left(OUT + "/out/sound.wav"); source, own, rate = recording(OUT + "/fs/%s.rec" % song)
start = max(range(RATE, len(heard) - 3 * RATE, RATE // 2), key=lambda i: heard[i:i + 2 * RATE].std()); piece = heard[start:start + 2 * RATE]; n = 1 << int(np.ceil(np.log2(len(source) + len(piece)))); far = np.fft.irfft(np.fft.rfft(source, n) * np.fft.rfft(piece[::-1], n), n)[len(piece) - 1:len(source)]
at = int(far.argmax()) - start; gains, snr = [], []
for i in range(start, len(heard) - 2 * N, N):
    y = heard[i:i + N]
    if abs(y).max() < 300: continue
    where = [q for q in range(at - 4, at + 5) if 0 <= i + q and i + q + N <= len(source)]
    if not where: break
    at = max(where, key=lambda q: alike(source[i + q:i + q + N], y)); x = source[i + at:i + at + N]; x = max((late(x, d) for d in np.linspace(-1, 1, 41)), key=lambda x: alike(x, y))
    g = x @ y / (x @ x); e = (y - g * x)[50:-50]; gains.append(g); snr.append(10 * np.log10((g * x)[50:-50] @ (g * x)[50:-50] / (e @ e + 1)))
if not snr: sys.exit("%s: nothing was heard" % song)
# What it would be with each sample held until the next, as libdragon's mixer does by itself: a crackle that goes with the music.
held = own[(np.arange(len(source) - 2 * N) * rate / RATE).astype(int).clip(0, len(own) - 1)]; crackle = []
for i in range(start + at, min(len(held), start + at + 200 * N) - N, N):
    y = held[i:i + N]; x = max((late(source[i:i + N], d) for d in np.linspace(-1, 2, 31)), key=lambda x: alike(x, y)); g = x @ y / (x @ x + 1); e = (y - g * x)[50:-50]; crackle.append(10 * np.log10((x @ x + 1) / (e @ e + 1)))
gain, clean, worst = 2 * np.median(gains), np.median(snr), np.median(crackle)
print("%s, %d a second: %.2f of the file's level, and %.1f dB over what is not it; held sample by sample it would be %.1f" % (song, rate, gain, clean, worst)); sys.exit(not (.9 < gain < 1.1 and clean > min(worst + 5, 33)))
