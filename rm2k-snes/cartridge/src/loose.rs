//! The loose code: the segments whose bank the build chooses.
//!
//! The runtime's code banks that are entered only with `jsl` —[`FAR2`],
//! [`FAR3`] and [`FAR4`]— are all the same to the code in them: fast, and
//! reached at a 24-bit address the linker writes. Which file goes in which
//! was nevertheless written in the file, `.segment "FAR3"`, by whoever
//! looked at what each cartridge had left that day, and each one that
//! filled up was a file to move by hand and look at again in every game. On
//! 2026-12-24 one night's branches filled the three in the test game's
//! `lint`.
//!
//! So a file that is entered only from far and calls nothing near may say
//! instead that it does not care: **a segment called [`LOOSE`] and a name
//! of its own**, `.segment "LOOSE_screen_dim"`. This reads how long each
//! one came out, from the object `ca65` leaves, and puts it in the room one
//! of the three banks has left. It is a segment per subsystem and not one
//! for all of them because what is left is in three pieces, and in the
//! cartridges with no free bank it is all there is: Vampires Dawn's debug
//! build had 4,987, 4,209 and 915 bytes, and a single segment would have
//! stopped at the first of those.
//!
//! **Where they do not fit, the code takes the whole of `$FF`**: its upper
//! half is data —the last fast slot of [`banks::slots`]—, and a cartridge
//! gives it up only then. The half that continues [`FAR4`] and not any free
//! one, because it is fast, because one run of 64 KB leaves no gap in the
//! middle, and because `FAR4` itself can then grow past its half. If the
//! data was in it, the packing runs again without that slot: see
//! `assemble_timed`.
//!
//! What a loose segment gives up is being next to anything: a `jsr` out of
//! it, or into it, lands wherever that address is in the bank it got.
//! `ca65` and `ld65` say nothing about that, and Goombario does, on every
//! cartridge: its `near` check.

use crate::banks::{segment_of, BANK_SIZE, FAR2, FAR3, FAR4, FAR4_AREA, HALF, TOP_GUARD};

/// How the name of a loose segment starts.
pub const LOOSE: &str = "LOOSE_";

/// A segment of an object file: its name, how many bytes it takes and what
/// its start has to be a multiple of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub name: String,
    pub size: usize,
    pub align: usize,
}

/// A code bank a loose segment can go in.
struct CodeBank {
    /// The segment pinned at its start.
    pinned: &'static str,
    bank: usize,
    /// Its `.cfg` area.
    area: String,
}

fn code_banks() -> [CodeBank; 3] {
    let own = |pinned, bank| CodeBank {
        pinned,
        bank,
        area: segment_of(bank),
    };
    [
        own("FAR2", FAR2.bank),
        own("FAR3", FAR3.bank),
        CodeBank {
            pinned: "FAR4",
            bank: FAR4.bank,
            area: FAR4_AREA.to_string(),
        },
    ]
}

/// A loose segment in the `.cfg` area it goes in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub segment: Segment,
    pub area: String,
}

/// Where a cartridge's loose code goes: what [`banks::cfg`] needs to know.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Placement {
    /// In the order they go in, which in each area is the one `ld65` lays
    /// them out in.
    pub loose: Vec<Placed>,
    /// The code has the whole of `$FF`, and the data does not have its
    /// upper half.
    pub whole_ff: bool,
}

/// How many bytes the code has in `$FF`: a half, or the bank but for
/// [`TOP_GUARD`], which holds for the code's tables as for the data's.
fn room_in_ff(whole: bool) -> usize {
    if whole {
        BANK_SIZE - TOP_GUARD
    } else {
        HALF
    }
}

/// The placement of the loose segments of `segments`, an object's; `Err`
/// says by how much one does not fit, with the whole of `$FF` too.
///
/// It does not look at whether the data is in `$FF`'s upper half: if the
/// answer takes it and it is, whoever asked packs the data again without it.
pub fn place(segments: &[Segment]) -> Result<Placement, String> {
    let ff = segments
        .iter()
        .find(|s| s.name == FAR4_SEGMENT)
        .map_or(0, |s| s.size);
    // `FAR4` alone past its half is the same case: the code needs the bank.
    if ff <= room_in_ff(false) {
        if let Ok(loose) = into(segments, false) {
            return Ok(Placement {
                loose,
                whole_ff: false,
            });
        }
    }
    into(segments, true).map(|loose| Placement {
        loose,
        whole_ff: true,
    })
}

const FAR4_SEGMENT: &str = "FAR4";

/// The largest first, each in the bank with most room left: what is left
/// over stays spread, and every bank keeps some for the pinned code that
/// grows in it. Where that leaves one out, each in the bank it fills best,
/// which leaves the gaps whole and packs tighter. Two segments of the same
/// size go by name, so the same object always gives the same ROM.
fn into(segments: &[Segment], whole: bool) -> Result<Vec<Placed>, String> {
    let mut loose: Vec<&Segment> = segments
        .iter()
        .filter(|s| s.name.starts_with(LOOSE))
        .collect();
    loose.sort_by_key(|s| (std::cmp::Reverse(s.size), &s.name));
    fill(segments, &loose, whole, false).or_else(|_| fill(segments, &loose, whole, true))
}

fn fill(
    segments: &[Segment],
    loose: &[&Segment],
    whole: bool,
    tight: bool,
) -> Result<Vec<Placed>, String> {
    let banks = code_banks();
    let size = |b: &CodeBank| {
        if b.pinned == FAR4_SEGMENT {
            room_in_ff(whole)
        } else {
            HALF
        }
    };
    // Up to where each one is full. Pinned code past its bank's end leaves
    // no room, and `ld65` says by how much.
    let mut used: Vec<usize> = banks
        .iter()
        .map(|b| {
            segments
                .iter()
                .find(|s| s.name == b.pinned)
                .map_or(0, |s| s.size)
        })
        .collect();
    let mut out = Vec::new();
    for s in loose {
        let end = |k: usize| used[k].next_multiple_of(s.align.max(1)) + s.size;
        let left = |k: usize| size(&banks[k]).checked_sub(end(k));
        let fitting = (0..banks.len()).filter_map(|k| Some((left(k)?, k)));
        // The first bank of the list on a tie.
        let chosen = if tight {
            fitting.min_by_key(|&(left, k)| (left, k))
        } else {
            fitting.max_by_key(|&(left, k)| (left, std::cmp::Reverse(k)))
        };
        let Some((_, k)) = chosen else {
            let over = (0..banks.len())
                .map(|k| end(k) - size(&banks[k]))
                .min()
                .unwrap_or(0);
            let rooms: Vec<String> = banks
                .iter()
                .zip(&used)
                .map(|(b, &u)| {
                    let free = size(b) as i64 - u as i64;
                    format!("{free} in ${:02X}", b.bank)
                })
                .collect();
            return Err(format!(
                "the code does not fit: {} takes {} bytes, and the code banks have {} \
                 left; {over} bytes over",
                s.name,
                s.size,
                rooms.join(", ")
            ));
        };
        used[k] = end(k);
        out.push(Placed {
            segment: (*s).clone(),
            area: banks[k].area.clone(),
        });
    }
    Ok(out)
}

/// The segments of an object file `ca65` wrote, with their sizes: what
/// `od65 --dump-segsize` prints, read here because the build needs only
/// `ca65` and `ld65` on the PATH.
///
/// The header is 32-bit words after the magic, the version and the flags:
/// each table's offset and size. A segment is the size of its record, its
/// name in the string pool, its flags, its size, its alignment and the
/// rest, and all but the first are written seven bits to a byte
/// (`ObjWriteVar`). See `WriteOneSeg` in `ca65`'s `segment.c`.
pub fn segments(object: &[u8]) -> Result<Vec<Segment>, String> {
    let mut at = Reader { object, at: 0 };
    let (magic, version) = (at.word()?, at.word()? & 0xFFFF);
    if magic != MAGIC || version != VERSION {
        return Err(format!(
            "an object of ca65 with magic ${magic:08X} and version ${version:04X}, and the \
             one known here is ${MAGIC:08X}, ${VERSION:04X}: another cc65, whose format has \
             to be read again"
        ));
    }
    let table = |k: usize| Reader {
        object,
        at: 8 + 8 * k,
    };
    let mut pool = Reader {
        object,
        at: table(STRINGS).word()?,
    };
    let mut names = Vec::new();
    for _ in 0..pool.var()? {
        let length = pool.var()?;
        names.push(pool.take(length)?);
    }
    let mut list = Reader {
        object,
        at: table(SEGMENTS).word()?,
    };
    let mut out = Vec::new();
    for _ in 0..list.var()? {
        let record = list.word()?;
        let next = list.at + record;
        let name = list.var()?;
        let _flags = list.var()?;
        let (size, align) = (list.var()?, list.var()?);
        let name = names.get(name).ok_or(CUT)?;
        out.push(Segment {
            name: String::from_utf8_lossy(name).into_owned(),
            size,
            align,
        });
        list.at = next;
    }
    Ok(out)
}

const MAGIC: usize = 0x616E_7A55;
const VERSION: usize = 0x0011;
/// Which of the header's tables each one is.
const SEGMENTS: usize = 2;
const STRINGS: usize = 7;
const CUT: &str = "an object of ca65 that ends before its tables say";

struct Reader<'a> {
    object: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let bytes = self.object.get(self.at..self.at + n).ok_or(CUT)?;
        self.at += n;
        Ok(bytes)
    }

    fn word(&mut self) -> Result<usize, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }

    fn var(&mut self) -> Result<usize, String> {
        let (mut value, mut shift) = (0usize, 0);
        loop {
            let b = self.take(1)?[0];
            // `ca65` writes 32 bits, which are five of these.
            if shift > 28 {
                return Err(CUT.into());
            }
            value |= ((b & 0x7F) as usize) << shift;
            shift += 7;
            if b & 0x80 == 0 {
                return Ok(value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::banks;

    fn seg(name: &str, size: usize) -> Segment {
        Segment {
            name: name.into(),
            size,
            align: 1,
        }
    }

    /// The three banks with this much left, and the loose segments.
    fn with(left: [usize; 3], loose: &[(&str, usize)]) -> Vec<Segment> {
        let mut out = vec![
            seg("CODE", 30000),
            seg("FAR2", HALF - left[0]),
            seg("FAR3", HALF - left[1]),
            seg("FAR4", HALF - left[2]),
        ];
        out.extend(loose.iter().map(|(n, s)| seg(n, *s)));
        out
    }

    fn areas(p: &Placement) -> Vec<(&str, &str)> {
        p.loose
            .iter()
            .map(|l| (l.segment.name.as_str(), l.area.as_str()))
            .collect()
    }

    #[test]
    fn each_goes_where_most_is_left_the_largest_first() {
        let p = place(&with(
            [900, 500, 700],
            &[("LOOSE_a", 100), ("LOOSE_b", 600), ("LOOSE_c", 100)],
        ))
        .unwrap();
        assert!(!p.whole_ff);
        assert_eq!(
            areas(&p),
            [
                ("LOOSE_b", "BANKC0"),
                ("LOOSE_a", FAR4_AREA),
                ("LOOSE_c", FAR4_AREA)
            ]
        );
    }

    /// Spread, 300 goes in the 500, which leaves no room for the 250s; the
    /// second try fills the 300 exactly.
    #[test]
    fn what_does_not_fit_spread_is_packed_tight() {
        let p = place(&with(
            [500, 300, 0],
            &[("LOOSE_a", 300), ("LOOSE_b", 250), ("LOOSE_c", 250)],
        ))
        .unwrap();
        assert!(!p.whole_ff);
        assert_eq!(
            areas(&p),
            [
                ("LOOSE_a", "BANKC1"),
                ("LOOSE_b", "BANKC0"),
                ("LOOSE_c", "BANKC0")
            ]
        );
    }

    #[test]
    fn what_does_not_fit_takes_the_whole_of_ff() {
        let p = place(&with([10, 10, 10], &[("LOOSE_a", 11)])).unwrap();
        assert!(p.whole_ff);
        assert_eq!(areas(&p), [("LOOSE_a", FAR4_AREA)]);
        // And so does `FAR4` past its half, with nothing loose.
        let mut grown = with([10, 10, 0], &[]);
        grown[3].size += 1;
        assert!(place(&grown).unwrap().whole_ff);
        assert!(!place(&with([0, 0, 0], &[])).unwrap().whole_ff);
    }

    #[test]
    fn what_fits_nowhere_says_by_how_much() {
        let room = HALF - TOP_GUARD;
        assert!(place(&with([0, 0, 0], &[("LOOSE_a", room)])).is_ok());
        let e = place(&with([0, 4, 0], &[("LOOSE_a", room + 7)])).unwrap_err();
        assert!(
            e.contains("LOOSE_a") && e.ends_with("; 7 bytes over"),
            "{e}"
        );
    }

    #[test]
    fn an_alignment_counts_what_it_skips() {
        let mut s = with([100, 0, 0], &[("LOOSE_a", 90)]);
        assert!(!place(&s).unwrap().whole_ff);
        // `FAR2` ends 100 bytes from the end, and the 36 up to a multiple of
        // 64 leave 64.
        s[4].align = 64;
        assert!(place(&s).unwrap().whole_ff);
    }

    #[test]
    fn an_object_of_another_ca65_is_refused() {
        let e = segments(&[0x55, 0x7A, 0x6E, 0x61, 0x12, 0, 0, 0]).unwrap_err();
        assert!(e.contains("another cc65"), "{e}");
        assert!(segments(&[0x55]).is_err());
    }

    #[test]
    fn the_banks_are_the_ones_the_map_declares() {
        let text = banks::cfg(&Placement::default());
        for b in code_banks() {
            assert!(text.contains(&format!("{}:     load = {}", b.pinned, b.area)));
        }
    }
}
