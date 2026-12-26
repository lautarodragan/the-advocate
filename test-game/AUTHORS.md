# The test game's assets, and whose they are

Every picture and sound in this folder but the `Picture/`, `Panorama/`, `Backdrop/`, `Title/`, `GameOver/` and `Movie/` ones,
`ChipSet/Winter.png`, `ChipSet/Depot.png`, `CharSet/Nobody.png`, `CharSet/Shade.png`, `CharSet/Pinwheel.png`, `CharSet/Menagerie.png`, `CharSet/Arboretum.png`, `System/Dusk.png` and `System/Paper.png`, which are this project's own, comes from **EasyRPG's RTP**, the free
replacement for RPG Maker 2000's run-time package:
<https://github.com/EasyRPG/RTP>, taken at commit `993d88c`
(2025-04-05). Its materials are licensed under the [Creative Commons
Attribution 4.0 International](https://creativecommons.org/licenses/by/4.0/)
license, some of them dedicated to the public domain under
[CC0](https://creativecommons.org/publicdomain/zero/1.0/); which one each
file has, and its author, is what its `AUTHORS.md` says, copied here for
each file used. The text of CC BY 4.0 is `LICENSE-CC-BY-4.0.txt`, next to
this file: the RTP's `COPYING`, unchanged.

| File | Year | Author | License | Author's page | Changes |
| :- | :- | :- | :- | :- | :- |
| `ChipSet/Exterior.png` | 2022 | Jason Perry | CC0 | <https://finalbossblues.itch.io/> | none: the RTP's file, byte for byte |
| `ChipSet/Winter.png` | 2026 | this project, from Jason Perry's `Exterior.png` | CC0 | none | ours: `Exterior.png` with its palette turned to a winter's —each colour's luminance pulled towards a pale blue—, the same indices, made by a script for `tests/test_tileset_swap.py` |
| `ChipSet/Depot.png` | 2026 | this project, from Jason Perry's `Exterior.png` and our `Picture/Gondola.png` | CC0 | none | ours: `Exterior.png` with the cable car of `Gondola.png` at half its size in upper slots 100 on, its near-magenta left transparent, for the depot and `tests/test_cable_car.py`; built by the converter from a recipe until 2026-12-12 |
| `Battle/Blow.png` | 2022 | Someoneman | CC0 | <https://github.com/Someoneman> | none: the RTP's file, byte for byte |
| `CharSet/People1.png` | 2023 | VictorSena | CC BY 4.0 | <https://vashmaker.blogspot.com/p/works.html> | none: the RTP's file, byte for byte |
| `CharSet/Object1.png` | 2017 | Tom Lemmens; the original chest Blarumyrran | CC BY 4.0; the original chest CC0 | <https://github.com/lemtom> | none: the RTP's file, byte for byte |
| `CharSet/People2.png` | 2023 | VictorSena | CC BY 4.0 | <https://vashmaker.blogspot.com/p/works.html> | none: the RTP's file, byte for byte |
| `CharSet/People3.png` | 2023 | VictorSena (characters 1, 2, 6 and 7); Easychar (3, 4, 5 and 8): R.C.O, Jason Perry and Marina Navarro Travesset | CC BY 4.0; Jason Perry's parts CC0 | <https://vashmaker.blogspot.com/p/works.html>, <https://jetrotal.github.io/easychar/> | none: the RTP's file, byte for byte. The yard uses only its first character, VictorSena's |
| `CharSet/Nobody.png` | 2026 | this project | CC0 | none | ours: a CharSet with not one opaque pixel, made by a script for `tests/test_routes.py`: what a route that changes a graphic to it leaves is a character that is not seen |
| `CharSet/Shade.png` | 2026 | this project | CC0 | none | ours: a dark blot and a slanted beam of pale light, drawn by a script for the shadows' shades, `tests/test_shades.py` |
| `CharSet/Pinwheel.png` | 2026 | this project | CC0 | none | ours: eight characters that are a whole 24x32 block of stripes facing up or down and a single dot facing sideways, so one that spins uploads the heaviest pose there is, made by a script for `tests/test_carousel.py` |
| `CharSet/Menagerie.png` | 2026 | this project | CC0 | none | ours: four characters of coloured bands whose poses are different animals, with more than fifteen colours each, made by a script for `tests/test_colours_of_the_poses_seen.py` |
| `CharSet/Arboretum.png` | 2026 | this project | CC0 | none | ours: six trees of 64x64, each with its fruit, cut in eight pieces of 16x32 in the middle of a pose each, 14 colours, drawn by a script for `tests/test_arboretum.py` |
| `FaceSet/Actor1.png` | 2024 | Garakuta | CC0 | <http://garakutamaker.blog.fc2.com/> | none: the RTP's file, byte for byte |
| `System/System.png` | 2011 | andwhyisit | CC BY 4.0, OGA-BY 3.0 | none given | none: the RTP's file, byte for byte |
| `System/Dusk.png` | 2026 | this project, from andwhyisit's `System.png` | CC BY 4.0, OGA-BY 3.0 | none given | ours: `System.png` with its background one flat plum and its frame, cursor and arrows turned to dusk's pinks —each colour's hue turned, the transparent one kept—, the text's colours and shadow untouched, made by a script for `tests/test_change_system.py` |
| `System/Paper.png` | 2026 | this project, from andwhyisit's `System.png` | CC BY 4.0, OGA-BY 3.0 | none given | ours: `System.png` with its 32x32 background replaced by a pattern of two tones in a checker and a dot whose place says which of its sixteen cells it is, the rest untouched, made by a script for `tests/test_show_window_list.py` |
| `Monster/Hornet.png` | 2018 | Orochii Zouveleki | CC BY 4.0 | <https://ragnarokrproject.com/> | none: the RTP's file, byte for byte |
| `Picture/Night.png` | 2026 | this project | CC0 | none | ours, not the RTP's: a near-black mask with a cone of light, 64 indices, drawn by a script for `tests/test_map_picture.py` |
| `Picture/Digit1.png` | 2026 | this project | CC0 | none | ours: an 8x10 digit in three colours, drawn by a script for `tests/test_pictures.py` |
| `Picture/Digit2.png` | 2026 | this project | CC0 | none | ours: an 8x10 digit in three colours, drawn by a script for `tests/test_pictures.py` |
| `Picture/Digit3.png` | 2026 | this project | CC0 | none | ours: an 8x10 digit in three colours, drawn by a script for `tests/test_pictures.py` |
| `Picture/0.png` | 2026 | this project | CC0 | none | ours: a 16x16 digit, white on a dark outline, drawn by a script for the parlour's scoreboard, `tests/test_counter.py` |
| `Picture/1.png` | 2026 | this project | CC0 | none | ours: a 16x16 digit, white on a dark outline, drawn by a script for the parlour's scoreboard, `tests/test_counter.py` |
| `Picture/2.png` | 2026 | this project | CC0 | none | ours: a 16x16 digit, white on a dark outline, drawn by a script for the parlour's scoreboard, `tests/test_counter.py` |
| `Picture/3.png` | 2026 | this project | CC0 | none | ours: a 16x16 digit, white on a dark outline, drawn by a script for the parlour's scoreboard, `tests/test_counter.py` |
| `Picture/4.png` | 2026 | this project | CC0 | none | ours: a 16x16 digit, white on a dark outline, drawn by a script for the parlour's scoreboard, `tests/test_counter.py` |
| `Picture/5.png` | 2026 | this project | CC0 | none | ours: a 16x16 digit, white on a dark outline, drawn by a script for the parlour's scoreboard, `tests/test_counter.py` |
| `Picture/6.png` | 2026 | this project | CC0 | none | ours: a 16x16 digit, white on a dark outline, drawn by a script for the parlour's scoreboard, `tests/test_counter.py` |
| `Picture/7.png` | 2026 | this project | CC0 | none | ours: a 16x16 digit, white on a dark outline, drawn by a script for the parlour's scoreboard, `tests/test_counter.py` |
| `Picture/8.png` | 2026 | this project | CC0 | none | ours: a 16x16 digit, white on a dark outline, drawn by a script for the parlour's scoreboard, `tests/test_counter.py` |
| `Picture/9.png` | 2026 | this project | CC0 | none | ours: a 16x16 digit, white on a dark outline, drawn by a script for the parlour's scoreboard, `tests/test_counter.py` |
| `Panorama/Mural.png` | 2026 | this project | CC0 | none | ours: 448x320 of sky, a wall with a door, a hill and a path, every 8x8 cell of two shades that write its column and its row, so that one in another's place shows, drawn by a script for `tests/test_mural.py` |
| `Panorama/Postern.png` | 2026 | this project | CC0 | none | ours: `Mural.png` with its door open, for `tests/test_mural.py` |
| `Panorama/Nocturne.png` | 2026 | this project | CC0 | none | ours: `Mural.png` in the night's colours, for `tests/test_mural.py` |
| `Panorama/Ember.png` | 2026 | this project | CC0 | none | ours: 320x240 of one red, for `tests/test_flat_sky.py` |
| `Picture/Awning.png` | 2026 | this project | CC0 | none | ours: a striped awning with a scalloped edge on a transparent 448x320, 3 colours, drawn by a script for `tests/test_mural.py` |
| `Picture/Casement.png` | 2026 | this project | CC0 | none | ours: a 64x32 piece of `Panorama/Mural.png` with a 32x24 hole, where it is on the mural, on a transparent 320x240, cut by a script for `tests/test_mask.py` |
| `Picture/Passer.png` | 2026 | this project | CC0 | none | ours: a 12x16 figure of one dark plum on a transparent 320x240, drawn by a script for `tests/test_mask.py` |
| `Picture/Watcher.png` | 2026 | this project | CC0 | none | ours: the same figure with two pale eyes, drawn by a script for `tests/test_mask.py` |
| `Picture/Glow.png` | 2026 | this project | CC0 | none | ours: 320x240 of black with a leaning oval of its transparent colour a little left of the middle, drawn by a script for `tests/test_screen_hole.py` |
| `Picture/PortraitWren.png` | 2026 | this project, from Garakuta's `FaceSet/Actor1.png` | CC0 | none | ours: face 1 of `Actor1.png` doubled, on a 96x120 slate, 15 colours after a transparent key, made by a script for the camp journal's portrait, `menus/journal.toml` |
| `Picture/Satchel.png` | 2026 | this project | CC0 | none | ours: a 320x240 leather frame with stitches over a dark lining, its title in Pillow's own font, drawn by a script for `tests/test_pieces.py` |
| `Picture/SatchelStrap.png` | 2026 | this project | CC0 | none | ours: a 100x200 strap with a buckle, drawn by a script for `tests/test_pieces.py` |
| `Picture/SatchelRope.png` | 2026 | this project | CC0 | none | ours: a 150x40 row of the satchel, a coil of rope and three lines of text, drawn by a script for `tests/test_pieces.py` |
| `Picture/SatchelSpade.png` | 2026 | this project | CC0 | none | ours: a 150x40 row of the satchel, a spade and three lines of text, drawn by a script for `tests/test_pieces.py` |
| `Picture/SatchelLantern.png` | 2026 | this project | CC0 | none | ours: a 150x40 row of the satchel, a lantern and three lines of text, drawn by a script for `tests/test_pieces.py` |
| `Picture/SatchelFlower.png` | 2026 | this project | CC0 | none | ours: a 30x40 blue flower in a frame, drawn by a script for `tests/test_pieces.py` |
| `Picture/Panel.png` | 2026 | this project | CC0 | none | ours: a 64x48 panel, a frame and twelve blues, drawn by a script for `tests/test_pictures.py` |
| `Picture/Bar.png` | 2026 | this project | CC0 | none | ours: a 320x16 bar in two greens, drawn by a script for `tests/test_pictures.py` |
| `Picture/Curtain.png` | 2026 | this project | CC0 | none | ours: a 320x240 curtain of one dark plum, drawn by a script for `tests/test_big_fade_on.py` |
| `Picture/Blackout.png` | 2026 | this project | CC0 | none | ours: a 320x240 sheet of black, drawn by a script for `tests/test_screen_dim.py` |
| `Picture/Drape.png` | 2026 | this project | CC0 | none | ours: a 320x240 drape of one teal, drawn by a script for `tests/test_big_under.py` |
| `Picture/Chart.png` | 2026 | this project | CC0 | none | ours: a 320x240 chart, a flat tan band over parchment noise of eight browns, every 8x8 cell of the noise its own so the console takes between 513 and 768 tiles for it, drawn by a script for `tests/test_small_over_big.py` |
| `Picture/Parchment.png` | 2026 | this project | CC0 | none | ours: a 320x240 sheet of parchment noise of eight browns, every 8x8 cell its own so the console takes more than 768 tiles for it, drawn by a script for `tests/test_small_over_big.py` |
| `Picture/Caption.png` | 2026 | this project | CC0 | none | ours: a 160x40 amber caption plate with rounded corners and a hole, in a transparent colour, 6 colours, drawn by a script for `tests/test_gallery.py` |
| `Picture/Banner.png` | 2026 | this project | CC0 | none | ours: a 256x40 banner of block letters, "BAND OF GOLD", in a transparent colour, 3 colours, drawn by a script for `tests/test_band.py` |
| `Picture/Marquee.png` | 2026 | this project | CC0 | none | ours: two lines of block letters, "THE GREEN" and "MEADOWS", in a 320x240 file of a transparent colour, 4 colours, drawn by a script for `tests/test_titles_over_the_map.py` |
| `Picture/Tapestry.png` | 2026 | this project | CC0 | none | ours: a 240x136 tapestry of red noise with a border, every 8x8 cell its own, 5 colours, drawn by a script for `tests/test_titles_over_the_map.py` |
| `Picture/Proscenium.png` | 2026 | this project | CC0 | none | ours: a gilt box with a dark inside, a quarter of a 320x80 file in, 8 colours, drawn by a script for `tests/test_message_frames.py` |
| `Picture/Valance.png` | 2026 | this project | CC0 | none | ours: a curtain's frame with nothing inside, 320x80, 23 colours, drawn by a script for `tests/test_message_frames.py` |
| `Picture/Backcloth.png` | 2026 | this project | CC0 | none | ours: a blue pattern, 320x80, 5 colours, to go under the one above, drawn by a script for `tests/test_message_frames.py` |
| `Picture/CueCard.png` | 2026 | this project | CC0 | none | ours: a ruled card, 160x58, 3 colours, drawn by a script for `tests/test_message_frames.py` |
| `FaceSet/Blank.png` | 2026 | this project | CC0 | none | ours: 192x192 of the transparent colour, a FaceSet that draws nothing, drawn by a script for `tests/test_message_frames.py` |
| `Picture/SpeakerAda.png` | 2026 | this project, from Garakuta's `FaceSet/Actor1.png` | CC0 | none | ours: face 0 of `Actor1.png` half as big again, on a slate gradient with a gilt edge, 72x71, some 200 colours, made by a script for `tests/test_message_portraits.py` |
| `Picture/SpeakerBo.png` | 2026 | this project, from Garakuta's `FaceSet/Actor1.png` | CC0 | none | ours: as `SpeakerAda.png`, from face 2 |
| `Picture/Tally.png` | 2026 | this project | CC0 | none | ours: a 40x16 red tally light and bar, one colour over a transparent one, drawn by a script for `tests/test_picture_lent.py` |
| `Picture/Rec.png` | 2026 | this project | CC0 | none | ours: a 48x20 red "REC" badge, 4 colours, drawn by a script for `tests/test_gallery.py` |
| `Picture/Static.png` | 2026 | this project | CC0 | none | ours: a 320x240 landscape under noise, so every 8x8 cell is its own, 95 colours after an unused magenta key, drawn by a script for `tests/test_big_pictures.py` |
| `Picture/Scroll.png` | 2026 | this project | CC0 | none | ours: a 320x400 page of bars like lines of text, taller than the screen, 5 colours, drawn by a script for `tests/test_big_pictures.py` |
| `Picture/Reel.png` | 2026 | this project | CC0 | none | ours: a 320x1000 strip of five pages of bars like lines of text, each with as many squares as its number and a diagonal across it, and a gap between pages in the transparent colour; four screens tall, 10 colours and the key, drawn by a script for `tests/test_fed_picture.py` |
| `Picture/SlideRed.png` | 2026 | this project | CC0 | none | ours: a 128x104 disc of fourteen reds speckled so that every 8x8 cell is its own, in a pale frame, 15 colours, drawn by a script for `tests/test_picture_turns.py` |
| `Picture/SlideGreen.png` | 2026 | this project | CC0 | none | ours: a 128x104 disc of fourteen greens speckled so that every 8x8 cell is its own, in a pale frame, 15 colours, drawn by a script for `tests/test_picture_turns.py` |
| `Picture/SlideBlue.png` | 2026 | this project | CC0 | none | ours: a 128x104 disc of fourteen blues speckled so that every 8x8 cell is its own, in a pale frame, 15 colours, drawn by a script for `tests/test_picture_turns.py` |
| `Picture/Lantern.png` | 2026 | this project | CC0 | none | ours: a 64x16 chequered sign with a yellow edge, 3 colours, drawn by a script for `tests/test_picture_turns.py` |
| `Picture/Heart1.png` | 2026 | this project | CC0 | none | ours: a 30x40 grey heart over three notches, one of them full, 9 colours, drawn by a script for `tests/test_hud.py` |
| `Picture/Heart2.png` | 2026 | this project | CC0 | none | ours: a 30x40 amber heart over three notches, two of them full, 9 colours, drawn by a script for `tests/test_hud.py` |
| `Picture/Heart3.png` | 2026 | this project | CC0 | none | ours: a 30x40 red heart over three notches, all of them full, 9 colours, drawn by a script for `tests/test_hud.py` |
| `Picture/Haze.png` | 2026 | this project | CC0 | none | ours: 640x240 of a blue-grey mist in 20 colours, two copies of a 320x240 one side by side so that sliding it by one loops with no seam, drawn by a script for `tests/test_veil_in_bg3.py` |
| `Picture/Sunrise.png` | 2026 | this project | CC0 | none | ours: a 320x240 sunrise, a ramp of warm colours and a sun, 48 colours, drawn by a script for `tests/test_big_pictures.py` |
| `Picture/Ripple.png` | 2026 | this project | CC0 | none | ours: 320x240 of vertical stripes, a disc and a band, 4 colours, drawn by a script for `tests/test_big_pictures.py` |
| `Picture/Gondola.png` | 2026 | this project | CC0 | none | ours: a 224x168 cable car under its cable, 11 colours after a magenta key and a few stray pixels of a near-magenta the depot's ChipSet leaves transparent, drawn by a script for the depot's ChipSet and `tests/test_cable_car.py` |
| `Panorama/Stars.png` | 2026 | this project | CC0 | none | ours: a 320x240 night sky that loops on x —bands of blue, stars, a moon and hills—, 11 colours, drawn by a script for `tests/test_terrace.py` |
| `Panorama/Dawn.png` | 2026 | this project | CC0 | none | ours: a 320x240 dawn —bands from purple to yellow, a sun, clouds and hills—, 8 colours, drawn by a script for `tests/test_panorama_swap.py` |
| `Panorama/Quilt.png` | 2026 | this project | CC0 | none | ours: a 640x480 quilt of 8x8 cells in 31 flat colours, no row or column of it repeating within 32 rows or 64 columns, so a strip of it that does not go up shows; too big for the console's 64x32 ring, made by a script for `tests/test_carousel.py` |
| `Backdrop/Arena.png` | 2026 | this project | CC0 | none | ours: a 320x160 battle backdrop —a dusk sky, a stone wall with arches and banners, a sand floor with a ring—, 9 colours, drawn by a script for the arena, map 37, and the strip, map 38, whose nodes in `src/maps.json` name it |
| `Backdrop/Ruins.png` | 2026 | this project | CC0 | none | ours: a 320x160 battle backdrop —a green dusk, broken pillars, a grass floor—, 8 colours, drawn by a script for the arena's Swarm, whose `EnemyEncounter` names it |
| `Backdrop/Tavern.png` | 2026 | this project | CC0 | none | ours: a 320x160 battle backdrop —a wall of planks, a stone hearth with its fire, two lanterns and a floor of flagstones—, 10 colours, drawn by a script for the terrain the Inn, map 52, is paved with, whose backdrop the ROM does not carry: `tests/test_inn.py` |
| `GameOver/GameOver.png` | 2026 | this project | CC0 | none | ours: a 320x240 sword stuck hilt up in a dark field under a crimson dusk, 10 colours, drawn by a script for `tests/test_game_over.py` |
| `Title/Title.png` | 2026 | this project | CC0 | none | ours: a 320x240 dusk —a dithered sky from purple to orange, a low sun and speckled green hills—, 17 colours, drawn by a script so that no two of its 8x8 tiles are alike and it does not fit the console's 8-bit title, for `tests/test_title.py` |
| `Music/Estro4-2.mid` | 1711; sequenced 2016 | Antonio Vivaldi; typeset and sequenced by the Mutopia Project | public domain | <https://www.mutopiaproject.org/ftp/VivaldiA/O3/vivaldi-o3/> | none: L'estro armonico, Op. 3 No. 4 (RV 550), Mutopia's `4/score-2.mid`, byte for byte, renamed |
| `Music/Rv540-1.mid` | 18th century; sequenced 2013 | Antonio Vivaldi; typeset and sequenced by the Mutopia Project | public domain | <https://www.mutopiaproject.org/ftp/VivaldiA/rv540/> | none: the Concerto in D minor for viola d'amore and lute, RV 540, Mutopia's `score-1.mid`, byte for byte, renamed |
| `Music/Estro5-1.mid` | 1711; sequenced 2016 | Antonio Vivaldi; typeset and sequenced by the Mutopia Project; changed by this project | public domain | <https://www.mutopiaproject.org/ftp/VivaldiA/O3/vivaldi-o3/> | its instruments: L'estro armonico, Op. 3 No. 5 (RV 519), Mutopia's `5/score-1.mid` with its program changes turned from violins to a harpsichord and from violas to a nylon guitar —each in its place, the same length—, so the test game has a theme whose samples no other shares, for `tests/test_music_package.py`; the change is CC0, like this project's own pictures |
| `Music/Estro6-1.mid` | 1711; sequenced 2016 | Antonio Vivaldi; typeset and sequenced by the Mutopia Project; changed by this project | public domain | <https://www.mutopiaproject.org/ftp/VivaldiA/O3/vivaldi-o3/> | its instruments: L'estro armonico, Op. 3 No. 6 (RV 356), Mutopia's `6/score-1.mid` with its program changes turned from violins to a flute and from violas to a clarinet —each in its place, the same length—, so that its samples weigh what the step into the gaps of `tests/test_music_package.py` needs: more than the free ARAM minus the shed's package, and few enough to go into the gap the musicians' theme leaves. Another SoundFont, or other rates in the converter, can move it out, and the test then says so with the weights; it is tuned again by choosing other instruments. The change is CC0, like this project's own pictures |
| `Sound/Bell.wav` | 2023 | lavendersiren | CC0 | <https://jingloria.wertercatt.com/dungeoncrashers/index.html> | none: the RTP's file, byte for byte |
| `Sound/Chime1.wav` | 2022 | JosephSeraph | CC0 | <https://twitter.com/SeraphCircle> | none: the RTP's file, byte for byte |
| `Sound/Decision2.wav` | 2016 | celestialghost8 | CC0 | <http://opengameart.org/content/8bit-sfx> | none: the RTP's file, byte for byte |
| `Sound/Knock.wav` | 2024 | nightskypatr0l | CC0 | <https://stanleycommz.carrd.co/> | none: the RTP's file, byte for byte |
| `Sound/Attack1.wav` | 2022 | null-painter-error | CC0 | <https://null-painter-error.itch.io/> | none: the RTP's file, byte for byte; the database's sound for an enemy's attack in battle |
| `Sound/Blow2.wav` | 2022 | null-painter-error | CC0 | <https://null-painter-error.itch.io/> | none: the RTP's file, byte for byte; the database's sound for an enemy hit in battle |
| `Sound/Damage2.wav` | 2024 | Gadesx | CC0 | <https://community.easyrpg.org/t/some-sfx-and-maybe-future-content/1079> | none: the RTP's file, byte for byte; the database's sound for an actor hit in battle |
| `Sound/Evade1.wav` | 2022 | null-painter-error | CC0 | <https://null-painter-error.itch.io/> | none: the RTP's file, byte for byte; the database's sound for a dodge in battle |
| `Sound/Collapse1.wav` | 2024 | Gadesx | CC0 | <https://community.easyrpg.org/t/some-sfx-and-maybe-future-content/1079> | none: the RTP's file, byte for byte; the database's sound for an enemy's death in battle |
| `Movie/Countdown.avi` | 2026 | this project | CC0 | none | ours: four seconds of generated bars with each picture's number drawn on it as eight squares, a white flash and a beep every second, made with `ffmpeg` alone by `tests/movie_clip.py` for `tests/test_movie.py` |

**The music is not the RTP's**: the MIDIs in `Music/` are the
[Mutopia Project](https://www.mutopiaproject.org)'s sequences of Vivaldi,
which it publishes in the public domain, as its listing of the composer
says: <https://www.mutopiaproject.org/cgibin/make-table.cgi?Composer=VivaldiA>.
The composition is public domain by age, and Mutopia's typesetting and
MIDI by its licence; what the cartridge plays them with is the SoundFont
the build is given, which is the machine's and not in this folder. The
MSU-1 tracks beside `release` are rendered by the build from those same
MIDIs with that same SoundFont —FluidR3_GM, under the MIT licence, in CI—,
and are not in this folder either: nothing third party goes into them
but the composition and the SoundFont's samples.

**The files are not changed; the cartridge does change them.** What the
console cannot show —more colours in the message window than its palette
holds— the converter merges when it builds the ROM, so the System and the
rest are seen in the cartridge with fewer colours than in the file. That is
a conversion the tools make, not an edit of the asset, and the build says
what it merged.

**Why the System is the RTP's and not one of ours.** RPG Maker needs one to
draw any window, and the message the test game's first test reads is in
one. The tools have no System of their own: the one that `rm2k-snes/screens/`
uses in its tests is a few flat colours made by formula, which says nothing
about how a real window converts. The RTP's has a frame, a gradient and
eleven text colours, like a game's.

**What is ours**: everything else in `test-game/` —the game written as text
in `src/`, its tests and their goldens—, like the rest of the repository.
The font the cartridge draws text with is not in here: it is the tools', in
`rm2k-snes/text/`, which says where it comes from (EasyRPG's rmg2000 font
by Zikmok, public domain / CC0; see `rm2k-snes/text/fonts/README.md`).
