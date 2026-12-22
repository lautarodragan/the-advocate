//! **XYZ, RPG Maker's own image format**, into the PNG that says the same.
//! RPG Maker 2003's editor writes every image it imports as one, and some
//! 2000 games carry them too.
//!
//! ```text
//! "XYZ1"            4 bytes
//! width, height     u16 little-endian each
//! a zlib stream of  768 bytes, 256 colours of R, G, B
//!                   width * height bytes, an index per pixel, row by row
//! ```
//!
//! What it holds is what an indexed PNG holds, so [`Xyz::to_png`] loses
//! nothing. The format is as easyrpg-player reads it, in `image_xyz.cpp`.

use std::fmt;
use std::io::Read;

const MAGIC: &[u8] = b"XYZ1";
const HEADER: usize = 8;
const PALETTE: usize = 256 * 3;

/// What is wrong with a file. It does not know the file's name: whoever
/// opened it says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// An image as the file holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Xyz {
    pub width: u16,
    pub height: u16,
    /// 256 colours, R, G and B each.
    pub palette: Vec<u8>,
    /// An index into the palette per pixel, row by row.
    pub indices: Vec<u8>,
}

impl Xyz {
    /// The image in `file`, a whole `.xyz`. One that is damaged is refused:
    /// RPG_RT does not draw it either.
    pub fn read(file: &[u8]) -> Result<Xyz, Error> {
        if !file.starts_with(MAGIC) {
            return Err(Error(
                "not an XYZ image: it does not start with \"XYZ1\"".into(),
            ));
        }
        if file.len() < HEADER {
            return Err(Error(format!(
                "a damaged XYZ image: {} bytes, and its header alone takes {HEADER}",
                file.len()
            )));
        }
        let width = u16::from_le_bytes([file[4], file[5]]);
        let height = u16::from_le_bytes([file[6], file[7]]);
        if width == 0 || height == 0 {
            return Err(Error(format!(
                "a damaged XYZ image: its header says {width}x{height}"
            )));
        }
        let expected = PALETTE as u64 + u64::from(width) * u64::from(height);
        // One byte more than it should hold is enough to know it holds too
        // much, and a damaged stream can not fill the memory.
        let mut data = Vec::new();
        flate2::read::ZlibDecoder::new(&file[HEADER..])
            .take(expected + 1)
            .read_to_end(&mut data)
            .map_err(|e| {
                Error(format!(
                    "a damaged XYZ image: its zlib stream breaks after {} of {expected} bytes: {e}",
                    data.len()
                ))
            })?;
        if data.len() as u64 != expected {
            return Err(Error(format!(
                "a damaged XYZ image: its header says {width}x{height}, {expected} bytes with \
                 the palette, and its zlib stream holds {}",
                if data.len() as u64 > expected {
                    "more".to_string()
                } else {
                    data.len().to_string()
                }
            )));
        }
        let indices = data.split_off(PALETTE);
        Ok(Xyz {
            width,
            height,
            palette: data,
            indices,
        })
    }

    /// The same image as an indexed PNG of 8 bits.
    ///
    /// **The 256 colours go in the file's order, the unused and the repeated
    /// ones too, and so do the indices**: RM2k's transparent colour is index
    /// 0 whatever colour it is, and a System's or a battler's colours are
    /// found by their index. A PNG optimizer would reorder them. No `tRNS`
    /// for the same reason: which index is transparent is RM2k's rule and
    /// not the file's, and a panorama or a backdrop has none.
    pub fn to_png(&self) -> Result<Vec<u8>, Error> {
        let broken = |e: png::EncodingError| Error(format!("cannot write it as a PNG: {e}"));
        let mut out = Vec::new();
        let mut encoder =
            png::Encoder::new(&mut out, u32::from(self.width), u32::from(self.height));
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_palette(self.palette.as_slice());
        // The filters predict a sample from its neighbour, and an index is
        // not close to another for being near it. `Best`, because the files
        // are committed and written once.
        encoder.set_filter(png::FilterType::NoFilter);
        encoder.set_compression(png::Compression::Best);
        let mut writer = encoder.write_header().map_err(broken)?;
        writer.write_image_data(&self.indices).map_err(broken)?;
        writer.finish().map_err(broken)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(data).unwrap();
        z.finish().unwrap()
    }

    /// 256 colours, with 0 and 7 the same: an optimizer would merge them.
    fn palette() -> Vec<u8> {
        let mut out: Vec<u8> = (0..=255u8).flat_map(|i| [i, 255 - i, i / 2]).collect();
        out.copy_within(0..3, 21);
        out
    }

    fn file(width: u16, height: u16, data: &[u8]) -> Vec<u8> {
        let mut out = b"XYZ1".to_vec();
        out.extend(width.to_le_bytes());
        out.extend(height.to_le_bytes());
        out.extend(zlib(data));
        out
    }

    /// 3x2, which is not square nor the same read in big endian.
    fn whole() -> Vec<u8> {
        file(3, 2, &[palette(), vec![7, 0, 255, 1, 7, 0]].concat())
    }

    #[test]
    fn the_png_has_the_same_palette_and_indices_entry_by_entry() {
        let image = Xyz::read(&whole()).unwrap();
        assert_eq!((image.width, image.height), (3, 2));
        let png = image.to_png().unwrap();
        let mut reader = png::Decoder::new(png.as_slice()).read_info().unwrap();
        let mut indices = vec![0; reader.output_buffer_size()];
        let frame = reader.next_frame(&mut indices).unwrap();
        assert_eq!((frame.width, frame.height), (3, 2));
        assert_eq!(frame.color_type, png::ColorType::Indexed);
        assert_eq!(frame.bit_depth, png::BitDepth::Eight);
        assert_eq!(indices, [7, 0, 255, 1, 7, 0]);
        let info = reader.info();
        assert_eq!(info.palette.as_deref(), Some(palette().as_slice()));
        assert!(info.trns.is_none());
    }

    fn refused(file: &[u8]) -> String {
        Xyz::read(file).unwrap_err().to_string()
    }

    #[test]
    fn a_damaged_file_says_what_is_wrong() {
        assert!(refused(b"").contains("does not start with"));
        assert!(refused(b"\x89PNG\r\n\x1a\n").contains("does not start with"));
        assert!(refused(b"XYZ1\x03\x00").contains("6 bytes"));
        let empty = refused(&file(0, 2, &palette()));
        assert!(empty.contains("0x2"), "{empty}");
        let whole = whole();
        let cut = refused(&whole[..whole.len() / 2]);
        assert!(cut.contains("zlib stream breaks"), "{cut}");
        let mut flipped = whole.clone();
        *flipped.last_mut().unwrap() ^= 1;
        let checksum = refused(&flipped);
        assert!(checksum.contains("zlib stream breaks"), "{checksum}");
        let short = refused(&file(3, 2, &[palette(), vec![0; 5]].concat()));
        assert!(
            short.contains("774 bytes") && short.contains("holds 773"),
            "{short}"
        );
        let long = refused(&file(3, 2, &[palette(), vec![0; 7]].concat()));
        assert!(long.contains("holds more"), "{long}");
    }
}
