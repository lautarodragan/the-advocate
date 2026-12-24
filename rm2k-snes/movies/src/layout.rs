//! Where a movie's pictures go on the console: how a picture of a size is
//! split over the fields it lasts, where each part lands in VRAM, the two
//! tilemaps that show it, and whether it fits at all.
//!
//! **How a picture gets to the screen.** It is in the middle of the screen
//! with black above and below. From the line under it to the line above it
//! in the next field nothing of it is drawn, so the screen is off and VRAM
//! takes a DMA from the MSU-1's data port, some 165 bytes a line. A whole
//! picture does not fit in one of those gaps, so it goes up in **parts**,
//! one a field, as many as the fields a picture lasts; and the ones before
//! the last must not touch what is on the screen, so they have **two
//! places** in VRAM, used in turn. The last part has **one**: while it goes
//! up the screen is off, and by the time it is back on the new picture is
//! the one shown. Right after it, in the same gap, go the palette and the
//! change of tilemap. So no field shows a mix of two pictures, and what
//! VRAM has to hold is one picture and all but the last part of another.
//!
//! The tilemaps never change: one for each place. Around the picture they
//! point at a blank tile, and colour 0 of every palette is black.
//!
//! What the ROM reads of all this is [`Layout::record`], a row of its
//! `movie_table`: see `movie.s` in the runtime.

/// The console's, NTSC: the lines of a field, and the ones it shows.
pub const LINES: usize = 262;
pub const SHOWN: usize = 224;
/// The master cycles of a line a DMA gets —40 of its 1364 are the DRAM's
/// refresh— and what a DMA takes for a byte.
pub const CYCLES_PER_LINE: usize = 1364 - 40;
pub const CYCLES_PER_BYTE: usize = 8;
/// The console's fields a second: 262 lines of 1364 master cycles, one of
/// them four shorter every other field, at 21.477272 MHz.
pub const FIELDS_PER_SECOND: f64 = 21_477_272.0 / (1364.0 * 262.0 - 2.0);
/// An 8-bit tile, the palette's 256 colours, and a tilemap of 32x32.
pub const TILE: usize = 64;
pub const PALETTE: usize = 512;
pub const MAP_BYTES: usize = 0x800;
const VRAM: usize = 0x10000;
/// The two tilemaps, at the end of VRAM, as a word address.
pub const MAPS_VRAM: usize = (VRAM - 2 * MAP_BYTES) / 2;
/// The most fields a picture can last: the parts' rows and places have this
/// many columns in [`Layout::record`], which is the runtime's `MV_PARTS`.
pub const MOST_FIELDS: usize = 4;

/// What a field's gap spends that is not a DMA, in lines: what the player
/// does around each row of tiles —its number read and compared, the DMA
/// set off—, and once a part —the wait for the line, the palette's number,
/// the tilemap, and the screen back on at the next horizontal blank, which
/// may be a whole line away—. **Measured, not derived**: the test game's
/// `test_movie.py` reads the most lines a part took, `MV_USED`, and holds
/// it under what this says; the prototype's 256x144, which used 117 of its
/// 118 lines, is 18,944 bytes in its longer part, 114.5 lines of DMA.
pub const LINES_A_ROW: f64 = 0.2;
pub const LINES_A_PART: f64 = 1.5;

/// A movie's size on the console and how long each of its pictures lasts:
/// what a project says in `[movie]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub width: usize,
    pub height: usize,
    /// The console's fields a picture lasts: 2 is some thirty a second.
    pub fields: usize,
}

impl Settings {
    /// The pictures a second: the console's, not the movie's, so that
    /// nothing drifts from the sound.
    pub fn rate(&self) -> f64 {
        FIELDS_PER_SECOND / self.fields as f64
    }

    /// As it goes into a cache's key.
    pub fn text(&self) -> String {
        format!("{}x{} in {} fields", self.width, self.height, self.fields)
    }
}

/// See the top of the module.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub settings: Settings,
    pub columns: usize,
    pub rows: usize,
    /// The rows of tiles of each part.
    pub parts: Vec<usize>,
    /// The first tile of each part, in each of the two places.
    pub places: [Vec<usize>; 2],
    /// The tile nothing is ever written to.
    pub blank: usize,
    /// The lines each part's gap needs, by [`LINES_A_ROW`] and
    /// [`LINES_A_PART`].
    pub needed: Vec<f64>,
}

impl Layout {
    /// The layout of `settings`, or why the console cannot show it: a size
    /// that is not whole tiles, or one whose parts do not fit in the lines a
    /// field leaves without picture or in VRAM.
    pub fn new(settings: Settings) -> Result<Layout, String> {
        let Settings {
            width,
            height,
            fields,
        } = settings;
        if width == 0 || !width.is_multiple_of(16) || width > 256 {
            return Err(format!(
                "a movie's width is a multiple of 16 up to 256, so that it is whole tiles and \
                 centred: {width} is not"
            ));
        }
        if height == 0 || !height.is_multiple_of(8) || height > SHOWN {
            return Err(format!(
                "a movie's height is a multiple of 8 up to {SHOWN}: {height} is not"
            ));
        }
        if !(1..=MOST_FIELDS).contains(&fields) {
            return Err(format!(
                "a movie's picture lasts 1 to {MOST_FIELDS} of the console's fields: {fields} is not"
            ));
        }
        let (columns, rows) = (width / 8, height / 8);
        if rows < fields {
            return Err(format!(
                "a movie {height} lines high has {rows} rows of tiles, fewer than its {fields} parts"
            ));
        }
        let parts: Vec<usize> = (0..fields)
            .map(|i| rows / fields + usize::from(i < rows % fields))
            .collect();
        let mut places = [Vec::new(), Vec::new()];
        let mut tile = 0;
        for buffer in 0..2 {
            for (i, r) in parts.iter().enumerate() {
                if buffer == 1 && i == fields - 1 {
                    let shared = places[0][i];
                    places[1].push(shared);
                } else {
                    places[buffer].push(tile);
                    tile += r * columns;
                }
            }
        }
        let blank = tile;
        let needed: Vec<f64> = parts
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let bytes = r * columns * TILE + if i == fields - 1 { PALETTE } else { 0 };
                (bytes * CYCLES_PER_BYTE) as f64 / CYCLES_PER_LINE as f64
                    + *r as f64 * LINES_A_ROW
                    + LINES_A_PART
            })
            .collect();
        let layout = Layout {
            settings,
            columns,
            rows,
            parts,
            places,
            blank,
            needed,
        };
        let black = layout.black_lines();
        let room = (VRAM - 2 * MAP_BYTES) / TILE;
        let longest = layout.needed.iter().cloned().fold(0.0, f64::max);
        // Not even all of them: the screen is back on at a line's end.
        if longest >= black as f64 {
            return Err(format!(
                "a movie of {width}x{height} at {:.1} pictures a second does not fit: a part of \
                 it takes {longest:.1} lines to go up, and a field has {black} without picture. \
                 Smaller, or with more fields a picture",
                settings.rate()
            ));
        }
        if blank + 1 > room {
            return Err(format!(
                "a movie of {width}x{height} at {:.1} pictures a second does not fit: VRAM would \
                 hold {} tiles of it, and has room for {room}. Smaller, or with fewer fields a \
                 picture",
                settings.rate(),
                blank + 1
            ));
        }
        Ok(layout)
    }

    /// The lines of a field without picture.
    pub fn black_lines(&self) -> usize {
        LINES - self.settings.height
    }

    /// The screen's lines above the picture.
    pub fn top(&self) -> usize {
        (SHOWN - self.settings.height) / 2
    }

    /// The first line under the picture, as the PPU counts them: the
    /// first one shown is line 1.
    pub fn off_line(&self) -> usize {
        self.top() + self.settings.height + 1
    }

    /// The bytes of a row of tiles.
    pub fn row_bytes(&self) -> usize {
        self.columns * TILE
    }

    /// The numbers a picture carries: one before each row, and the
    /// palette's.
    pub fn numbers(&self) -> usize {
        self.rows + 1
    }

    /// The bytes of a picture in the stream, its numbers too.
    pub fn picture_bytes(&self) -> usize {
        self.rows * self.row_bytes() + PALETTE + 2 * self.numbers()
    }

    /// The two tilemaps, the first place's and the second's, as they go to
    /// VRAM at [`MAPS_VRAM`]. The picture's first row is the map's second:
    /// whatever is above and below it, going round, is blank.
    pub fn tilemaps(&self) -> Vec<u8> {
        let left = (32 - self.columns) / 2;
        let mut out = Vec::with_capacity(2 * MAP_BYTES);
        for places in &self.places {
            let mut cells = vec![self.blank as u16; 32 * 32];
            let mut y = 1;
            for (first, rows) in places.iter().zip(&self.parts) {
                for n in 0..rows * self.columns {
                    cells[(y + n / self.columns) * 32 + left + n % self.columns] =
                        (first + n) as u16;
                }
                y += rows;
            }
            out.extend(cells.iter().flat_map(|c| c.to_le_bytes()));
        }
        out
    }

    /// The movie's row of the ROM's `movie_table`, after the four bytes of
    /// where its entry is in the `.msu`, which whoever writes the `.msu`
    /// knows: little-endian words, in the order of the runtime's `MV_*` in
    /// `movie.s`, and [`RECORD`] bytes.
    pub fn record(&self, pictures: usize, track: u16) -> Vec<u8> {
        let fields = self.settings.fields;
        let mut words: Vec<u16> = vec![
            pictures as u16,
            track,
            (fields * 2) as u16,
            self.row_bytes() as u16,
            self.off_line() as u16,
            // The PPU shows line `scroll + 1` on its first line.
            ((8 + 1024 - self.top() - 1) & 0x3FF) as u16,
            self.picture_bytes() as u16,
            (self.picture_bytes() >> 16) as u16,
            self.numbers() as u16,
            self.black_lines() as u16,
        ];
        let column = |values: &[usize]| {
            let mut out: Vec<u16> = values.iter().map(|&v| v as u16).collect();
            out.resize(MOST_FIELDS, 0);
            out
        };
        words.extend(column(&self.parts));
        // The places as VRAM word addresses, the first's and the second's.
        for places in &self.places {
            let at: Vec<usize> = places.iter().map(|p| p * TILE / 2).collect();
            words.extend(column(&at));
        }
        // And the blank tile's, which the player clears.
        words.push((self.blank * TILE / 2) as u16);
        let out: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(out.len(), RECORD);
        out
    }
}

/// The bytes of [`Layout::record`].
pub const RECORD: usize = 2 * (10 + 3 * MOST_FIELDS + 1);

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(width: usize, height: usize, fields: usize) -> Result<Layout, String> {
        Layout::new(Settings {
            width,
            height,
            fields,
        })
    }

    /// What the prototype played on the console, and what it refused: the
    /// largest sizes at each rate, and the first that do not fit, each by
    /// what it breaks.
    #[test]
    fn the_sizes_that_fit_are_the_ones_the_console_played() {
        for (w, h, f) in [
            (224, 144, 2),
            (256, 144, 2),
            (192, 160, 2),
            (224, 104, 1),
            (224, 160, 3),
            (192, 184, 3),
        ] {
            assert!(layout(w, h, f).is_ok(), "{w}x{h} in {f}");
        }
        let lines = layout(256, 152, 2).unwrap_err();
        assert!(lines.contains("lines to go up"), "{lines}");
        let lines = layout(224, 112, 1).unwrap_err();
        assert!(lines.contains("lines to go up"), "{lines}");
        let vram = layout(256, 144, 3).unwrap_err();
        assert!(vram.contains("VRAM would hold"), "{vram}");
        for (w, h, f) in [(200, 144, 2), (224, 100, 2), (224, 144, 0), (224, 144, 5)] {
            assert!(layout(w, h, f).is_err(), "{w}x{h} in {f}");
        }
    }

    /// 224x144 in two fields: nine rows a part, the first part in two
    /// places and the second in one, and the blank tile after them.
    #[test]
    fn the_last_part_has_one_place_and_the_others_two() {
        let l = layout(224, 144, 2).unwrap();
        assert_eq!((l.columns, l.rows), (28, 18));
        assert_eq!(l.parts, [9, 9]);
        assert_eq!(l.places, [vec![0, 252], vec![504, 252]]);
        assert_eq!(l.blank, 756);
        assert_eq!(l.top(), 40);
        assert_eq!(l.off_line(), 185);
        assert_eq!(l.black_lines(), 118);
        assert_eq!(l.picture_bytes(), 224 * 144 + 512 + 2 * 19);
        // An odd count of rows: the first parts take the extra ones.
        assert_eq!(layout(192, 184, 3).unwrap().parts, [8, 8, 7]);
    }

    /// Every cell of the picture points at its tile in its place, and every
    /// other cell at the blank one.
    #[test]
    fn the_tilemaps_show_each_place_and_blank_around() {
        let l = layout(224, 144, 2).unwrap();
        let maps = l.tilemaps();
        assert_eq!(maps.len(), 2 * MAP_BYTES);
        let cell = |map: usize, x: usize, y: usize| {
            let at = map * MAP_BYTES + (y * 32 + x) * 2;
            u16::from_le_bytes([maps[at], maps[at + 1]]) as usize
        };
        for map in 0..2 {
            assert_eq!(cell(map, 0, 0), l.blank);
            assert_eq!(cell(map, 1, 1), l.blank);
            assert_eq!(cell(map, 30, 5), l.blank);
            assert_eq!(cell(map, 2, 19), l.blank);
            assert_eq!(cell(map, 2, 1), l.places[map][0]);
            assert_eq!(cell(map, 29, 9), l.places[map][0] + 9 * 28 - 1);
            assert_eq!(cell(map, 2, 10), l.places[map][1]);
            assert_eq!(cell(map, 29, 18), l.places[map][1] + 9 * 28 - 1);
        }
    }

    #[test]
    fn the_record_is_what_the_runtime_reads() {
        let l = layout(224, 144, 2).unwrap();
        let r = l.record(300, 1000);
        let word = |k: usize| u16::from_le_bytes([r[2 * k], r[2 * k + 1]]) as usize;
        assert_eq!(r.len(), RECORD);
        assert_eq!((word(0), word(1), word(2)), (300, 1000, 4));
        assert_eq!((word(3), word(4)), (28 * 64, 185));
        // The first line shown is the map's line 8 less the 40 above.
        assert_eq!(word(5), (1024 + 8 - 40 - 1) & 0x3FF);
        assert_eq!(word(6) | word(7) << 16, l.picture_bytes());
        assert_eq!((word(8), word(9)), (19, 118));
        assert_eq!([word(10), word(11), word(12), word(13)], [9, 9, 0, 0]);
        assert_eq!([word(14), word(15)], [0, 252 * 32]);
        assert_eq!([word(18), word(19)], [504 * 32, 252 * 32]);
        assert_eq!(word(22), 756 * 32);
    }
}
