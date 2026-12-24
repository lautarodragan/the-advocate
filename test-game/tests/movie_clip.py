"""The test game's movie, `Movie/Countdown.avi`: what is in it, for
`test_movie.py`, and how it is made, with `ffmpeg`, from nothing but this
file —`python3 tests/movie_clip.py`, standing in `test-game/`—. The file is
committed, as every asset of the game: this is run only to change it.

Four seconds at thirty pictures a second, 160x120, MPEG-4 with ADPCM sound
in an AVI, which is what RPG Maker 2000 plays. Each picture says which one
it is, so that what the console shows can be read back from its screen:

* **the top band** is the picture's number in eight squares, white for a
  one and black for a zero, the high bit on the left;
* **the middle** is a gradient —red across, green down, and a blue that
  changes with every picture—, more colours than a picture keeps on the
  console;
* **the bottom band** is black, with a bar that moves a little every
  picture, and **white for three pictures every second**, from the
  fifteenth of each: that is when the sound, silent otherwise, plays a
  tenth of a second of a 1 kHz tone. A flash on the screen and a beep in
  the same moment: how far apart the console puts them is measured.
"""

import math
import os
import struct
import subprocess
import sys
import tempfile

WIDTH, HEIGHT = 160, 120
RATE = 30
PICTURES = 4 * RATE
# The bands, in lines.
TOP, BOTTOM = 24, 96
BITS = 8
# The flashes and their beeps: the first picture of each, and how many
# pictures each lasts.
FLASH_EVERY, FLASH_AT, FLASH_LASTS = RATE, RATE // 2, 3
BEEP_HZ = 1000
SOUND_RATE = 22050


def flashes(n):
    """Whether picture `n` is one of a flash."""
    return FLASH_AT <= n % FLASH_EVERY < FLASH_AT + FLASH_LASTS


def picture(n):
    """Picture `n`, as RGB bytes."""
    out = bytearray()
    for y in range(HEIGHT):
        for x in range(WIDTH):
            if y < TOP:
                bit = BITS - 1 - x * BITS // WIDTH
                v = 255 if n >> bit & 1 else 0
                out += bytes((v, v, v))
            elif y < BOTTOM:
                out += bytes((x * 255 // (WIDTH - 1),
                              (y - TOP) * 255 // (BOTTOM - TOP - 1),
                              n * 2 % 256))
            else:
                bar = n * 2 % WIDTH
                v = 255 if flashes(n) or bar <= x < bar + 8 else 0
                out += bytes((v, v, v))
    return bytes(out)


def sound():
    """The whole sound, mono, sixteen bits."""
    samples = []
    for k in range(PICTURES * SOUND_RATE // RATE):
        n = k * RATE // SOUND_RATE
        v = math.sin(2 * math.pi * BEEP_HZ * k / SOUND_RATE) if flashes(n) else 0
        samples.append(int(v * 16000))
    return struct.pack("<%dh" % len(samples), *samples)


def read_number(image, left, top, width, height):
    """The number the top band of a picture says, where the picture is
    `width` x `height` at (`left`, `top`) of `image`, a PIL one: each
    square's middle, white or not. And whether its bottom band flashes."""
    line = top + height * TOP // HEIGHT // 2
    number = 0
    for bit in range(BITS):
        x = left + (2 * bit + 1) * width // (2 * BITS)
        number = number << 1 | (sum(image.getpixel((x, line))[:3]) > 384)
    low = top + height * (BOTTOM + HEIGHT) // HEIGHT // 2
    # Three points, and two say: the bar covers one at most.
    white = sum(sum(image.getpixel((left + width * k // 8, low))[:3]) > 384
                for k in (1, 4, 7))
    return number, white >= 2


def main():
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    out = os.path.join(here, "Movie", "Countdown.avi")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        video, audio = os.path.join(tmp, "v.rgb"), os.path.join(tmp, "a.pcm")
        with open(video, "wb") as f:
            for n in range(PICTURES):
                f.write(picture(n))
        with open(audio, "wb") as f:
            f.write(sound())
        subprocess.run(
            ["ffmpeg", "-nostdin", "-loglevel", "error", "-y",
             "-f", "rawvideo", "-pix_fmt", "rgb24",
             "-s", "%dx%d" % (WIDTH, HEIGHT), "-r", str(RATE), "-i", video,
             "-f", "s16le", "-ar", str(SOUND_RATE), "-ac", "1", "-i", audio,
             # Nothing of this machine in the file: no encoder's name, no
             # date.
             "-fflags", "+bitexact", "-flags:v", "+bitexact",
             "-flags:a", "+bitexact", "-map_metadata", "-1",
             "-c:v", "mpeg4", "-q:v", "4", "-g", "30",
             "-c:a", "adpcm_ms", out],
            check=True)
    print("%s: %d bytes" % (out, os.path.getsize(out)))


if __name__ == "__main__":
    sys.exit(main())
