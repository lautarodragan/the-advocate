# rm2k-snes-images: a game's pictures on the console

The pictures of an RPG Maker 2000 game, brought to a Super Nintendo's
screen and palettes: scaled, toned where the console tones, and down to the
colours they get. It is one stage of a converter —see "One stage of a
converter" in `../battle/README.md`— and it answers with pixels: which
pictures a cartridge carries, and the bytes that carry them, are its
caller's.

The converter calls the seven below as functions, in `stage`, each with its
request typed in `request`. **It is a library and nothing else**: until
2026-11-27 it had a binary, a `main` over `backdrops`, `battlers` and
`animations` that a game's tests asked for the pictures they compared the
ROM against; they compare it against goldens now.

## The seven pictures

* **`fullscreen`**: a picture that fills the screen at 8 bits a pixel —a
  title, a Game Over—, as its distinct 8x8 tiles, their palette and the
  tilemap. Its colours are kept by use, black first, and its indices come
  already shifted to the CGRAM entry they start at.
* **`picture`**: the picture of a `ShowPicture`. RM2k's screen is bigger
  than the console's, and the position is the picture's centre: both
  corners go through the same arithmetic, and the picture is brought to the
  size between them. Fifteen colours, kept by use, for a sprite palette.
  At a zoom, if the request says one, and with its transparent colour at
  index 0; and if it goes with the map, not scaled to the console's
  screen —the map is not—, only zoomed, with its corner relative to its
  centre.
* **`background`**: the picture of a `ShowPicture` too big for the
  sprites, as a 4bpp background layer: drawn where it lands on a canvas
  the width of the screen —taller, if it hangs past the top or the bottom
  and its tiles fit—, its colours brought down by Adeleine into the
  palettes it is given so that each cell draws with one, and cut by
  Voodoo into distinct tiles, mirrored ones reused, and a tilemap. **Or
  cropped**, if the request says from which pixel: the console's screen
  cut out of the picture there, not scaled, for a picture that is a
  capture of RM2k's screen —the console does not scale the map, so only
  its window of the capture matches it—.
* **`pieces`**: a big picture with others over it, each at its place, in
  one background layer: what is always over the backdrop drawn into it,
  the backdrop in the palettes the others leave, and each of those as the
  cells it covers, whole, in a palette and tiles of its number's. Two
  numbers whose cells meet on the console's screen are moved to the
  8-pixel grid. If they do not fit, it answers why.
* **`backdrops`**: a battle's backdrop, in quality —kept by use, from a
  CGRAM entry on— and in the light fallback, a fraction of the size with
  its colours merged by what shows the least.
* **`battlers`**: an enemy's picture, turned by its hue, at the scene's
  scale, cut at half its alpha —a pixel is the battler's or the
  backdrop's— and merged by what shows the least into fifteen colours.
* **`animations`**: a battle animation's frames as the objects the
  console draws them with. Each cell is toned with the console's
  arithmetic, at fifteen bits, and stacked over the ones before; a pixel
  is drawn from half its alpha; the colours are chosen over every frame at
  once, because the palette is uploaded once; and each frame is cropped to
  what it draws and cut into 32x32 and 8x8 objects, packed in rows of
  blocks of 64 tiles, the frames that draw the same sharing a drawing. It
  is answered once for each room asked —how many rows of blocks a map
  has—: at its size where its biggest drawing fits, and shrunk whole by
  the largest percent that fits where it does not. The animation is read
  from the dump, by number.

**The sizes come in the request**: the screen, the scene, the box, how
many colours and from which CGRAM entry. They are the cartridge's numbers,
which its caller also writes down for the console, and this way they are
written in one place. **The files come in the request too**: finding a
picture in a game's folder or in the RTP is the caller's.

## What each step is

What RM2k draws is `rm2k-render`'s, used as a library. The rest:

* the scaling is LANCZOS, the `image` crate's, through `rm2k-render`'s
  `Picture::resized`: a standard library instead of a copy of Pillow's to
  the bit, which rounds differently at the hard edges;
* the cells of an animation are stacked with Pillow's `alpha_composite`
  (`composite.rs`), which computes the alpha of the result too;
* the tone is RM2k's `ToneBlit` at fifteen bits, the same arithmetic the
  console runs on a tinted palette (`tint.rs`);
* the colours are Adeleine's: `keep_most_used` or `merge_least_visible`, and
  for a background layer `reduce_colors` too; its tiles, Voodoo's.

## The tests

`tests/answers.rs` converts the small game in `tests/game/` —indexed PNGs
with gradients and noise, a battler and a sheet with their colour key, and
three animations in the dump's shape— and compares each answer, as
canonical JSON, against a sha256: what this crate answered on 2026-10-02,
a check against regressions and not an independent answer. They need no
game.
