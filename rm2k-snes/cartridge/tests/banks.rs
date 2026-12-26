//! The bank packing.
//!
//! What these guard is not that the filling is pretty but that it respects
//! what the generated data declares: a block that crosses a bank is uploaded
//! by DMA reading the start of its own bank from the middle onwards, and that
//! does not fail at assembly, it fails by drawing garbage. The big net is whatever runs the
//! ROMs; this is the small one, and it makes an error show up here and not
//! in a screenshot.

use cartridge::banks::{
    self, cfg, file_offset, pack_texts, segment_of, size, slots, Slot, BANK_SIZE, HALF,
};
use cartridge::loose::{Placed, Placement, Segment};

const B2: &str = ".segment \"BANKC2\"";
const B3: &str = ".segment \"BANKC3\"";

/// Runs the packing over one or two texts, into `slots`: what each becomes,
/// and (pieces, banks).
fn resolve_into(texts: &[&str], slots: &[Slot]) -> Result<(Vec<String>, (usize, usize)), String> {
    let names: Vec<String> = (0..texts.len()).map(|i| format!("part{i}.inc")).collect();
    let (out, packing) = pack_texts(&names, texts, slots)?;
    Ok((out, (packing.pieces, packing.banks)))
}

/// The same, into the cartridge's.
fn resolve(texts: &[&str]) -> Result<(Vec<String>, (usize, usize)), String> {
    resolve_into(texts, &slots())
}

/// What the packing wrote in `bank`'s segment.
fn bank(text: &str, bank: usize) -> &str {
    let (_, rest) = split_at(text, &format!(".segment \"{}\"", segment_of(bank)));
    rest.split(".segment").next().unwrap()
}

fn whole(bank: usize) -> Slot {
    Slot {
        bank,
        start: 0,
        size: BANK_SIZE,
    }
}

fn one(text: &str) -> (String, (usize, usize)) {
    let (mut out, count) = resolve(&[text]).unwrap();
    (out.remove(0), count)
}

fn bytes(n: usize) -> String {
    format!("    .byte {}\n", vec!["$00"; n].join(","))
}

fn rodata() -> String {
    ".segment \"RODATA\"\n".to_string()
}

fn split_at<'a>(text: &'a str, marker: &str) -> (&'a str, &'a str) {
    let i = text.find(marker).expect("the marker is there");
    (&text[..i], &text[i + marker.len()..])
}

#[test]
fn rodata_becomes_the_bank_where_the_data_starts() {
    let (out, count) = one(&(rodata() + ".block 16\n" + &bytes(1)));
    assert!(out.contains(B2) && !out.contains("RODATA") && !out.contains(".block"));
    assert_eq!(count, (1, 1));
}

#[test]
fn a_block_that_does_not_fit_goes_to_another_bank() {
    // The case that gives meaning to everything: a block is never split. The
    // big one goes first, and the 16 bytes no longer fit in the 8 it leaves.
    let text = rodata()
        + ".block 16\nsmall:\n"
        + &bytes(16)
        + &format!(".block {}\nlabel:\n", BANK_SIZE - 8)
        + &bytes(8).repeat((BANK_SIZE - 8) / 8);
    let (out, count) = one(&text);
    let (b2, b3) = split_at(&out, B3);
    assert!(b2.contains("label:") && b3.contains("small:"));
    assert_eq!(count, (2, 2));
}

#[test]
fn first_fit_decreasing_fills_the_gaps() {
    // In order, two blocks of more than half a bank and two of less ask for
    // three banks. From largest to smallest, two.
    let half = BANK_SIZE / 2;
    let mut text = rodata();
    for (name, n) in [
        ("a", half + 16),
        ("b", half + 16),
        ("c", half - 16),
        ("d", half - 16),
    ] {
        text += &format!(".block {n}\n{name}:\n");
        text += &bytes(16).repeat(n / 16);
    }
    let (out, count) = one(&text);
    assert_eq!(count, (4, 2));
    let (b2, b3) = split_at(&out, B3);
    assert!(b2.contains("a:") && b2.contains("c:") && b3.contains("b:") && b3.contains("d:"));
}

#[test]
fn one_bigger_than_a_bank_starts_a_bank_and_lends_the_rest() {
    let text = rodata()
        + ".block 64\nsmall:\n"
        + &bytes(16).repeat(4)
        + &format!(".block {}\ntexts:\n", BANK_SIZE + 32)
        + &bytes(16).repeat(BANK_SIZE / 16 + 2);
    let (out, count) = one(&text);
    assert_eq!(count, (2, 2));
    let (b2, b3) = split_at(&out, B3);
    assert_eq!(
        b2.split('\n').nth(1),
        Some("texts:"),
        "it has to start the bank"
    );
    assert!(b3.contains("small:") && b3.find("small:") > b3.find("$00"));
}

#[test]
fn the_exact_edge_fits() {
    let (out, _) = one(&(rodata() + &format!(".block {BANK_SIZE}\n")));
    assert!(!out.contains(B3));
}

#[test]
fn a_full_bank_is_left_before_the_label() {
    // A label at the end of a bank would point outside the ROM.
    let (out, _) = one(&(rodata() + &bytes(16).repeat(BANK_SIZE / 16) + "label:\n" + &bytes(1)));
    assert!(out.find(B3) < out.find("label:"));
}

#[test]
fn what_does_not_fit_is_split_between_two_banks() {
    let (out, _) = one(&(rodata()
        + &bytes(16).repeat(BANK_SIZE / 16 - 1)
        + &bytes(8)
        + "    .word $1111,$2222,$3333,$4444,$5555,$6666\n"));
    let (before, after) = split_at(&out, B3);
    assert!(before.contains("$1111, $2222, $3333, $4444"));
    assert!(after.contains("$5555, $6666") && !after.contains("$4444"));
}

#[test]
fn a_word_is_not_split() {
    let error = resolve(&[&(rodata()
        + &bytes(16).repeat(BANK_SIZE / 16 - 1)
        + &bytes(15)
        + "    .word $1111,$2222\n")])
    .unwrap_err();
    assert!(error.contains("middle of a"), "{error}");
}

#[test]
fn what_is_not_rodata_does_not_count() {
    let (out, _) = one(&(rodata()
        + &bytes(16)
        + ".segment \"TABLES\"\n"
        + &bytes(BANK_SIZE - 16)
        + &rodata()
        + &format!(".block {}\n", BANK_SIZE - 16)));
    assert!(!out.contains(B3));
    assert!(out.contains(".segment \"TABLES\""));
}

#[test]
fn the_banks_go_at_the_end_of_the_last_file() {
    let first = rodata() + "CONSTANT = 7\n.block 16\none:\n" + &bytes(16);
    let second = rodata() + &format!(".block {0}\nother:\n     .res {0}\n", BANK_SIZE - 8);
    let (out, _) = resolve(&[&first, &second]).unwrap();
    assert!(!out[0].contains("BANK") && !out[0].contains("one:"));
    assert!(out[0].contains("CONSTANT = 7"));
    assert!(out[1].contains(B2) && out[1].contains(B3) && out[1].contains("one:"));
}

#[test]
fn what_does_not_fit_in_the_cartridge_says_so() {
    let fit = slots().iter().filter(|s| s.size == BANK_SIZE).count();
    let mut text = rodata();
    for k in 0..=fit {
        text += &format!(".block {0}\nb{k}:\n     .res {0}\n", BANK_SIZE);
    }
    let error = resolve(&[&text]).unwrap_err();
    assert!(error.contains("does not fit"), "{error}");
}

#[test]
fn the_fast_banks_go_first() {
    let mut text = rodata();
    let fast = slots()
        .iter()
        .filter(|s| s.size == BANK_SIZE && s.fast())
        .count();
    for k in 0..=fast {
        text += &format!(".block {0}\nb{k}:\n     .res {0}\n", BANK_SIZE);
    }
    let (out, _) = one(&text);
    let (before, after) = split_at(&out, ".segment \"BANK42\"");
    // The last whole fast bank is `$FE`: `$FF`'s low half is `FAR4`.
    assert!(before.contains(".segment \"BANKFE\"") && !after.contains("BANKC"));
    assert!(after.contains(&format!("b{fast}:")));
}

#[test]
fn a_half_takes_what_fits_in_it() {
    // The 40 KB one does not fit in what the big one leaves, nor in the half:
    // it opens the slow bank. The 30 KB one fits in neither of the two open
    // ones, and opens the half.
    let slots = [
        whole(0xC2),
        Slot {
            bank: 0xC0,
            start: 0,
            size: HALF,
        },
        whole(0x42),
    ];
    let text = rodata()
        + ".block 61440\nbig:\n     .res 61440\n"
        + ".block 40960\nmiddle:\n     .res 40960\n"
        + ".block 30720\nsmall:\n     .res 30720\n";
    let (out, count) = resolve_into(&[&text], &slots).unwrap();
    assert_eq!(count, (3, 3));
    assert!(bank(&out[0], 0xC0).contains("small:"), "{}", out[0]);
    assert!(bank(&out[0], 0x42).contains("middle:"), "{}", out[0]);
}

#[test]
fn a_chain_does_not_cross_between_two_runs() {
    // `$C2:FFFF` is not followed by `$42:0000`: the stream that does not fit
    // in the 16 bytes left starts in the next bank instead of crossing.
    let slots = [whole(0xC2), whole(0x42)];
    let text = rodata()
        + &format!(".block {0}\nbig:\n     .res {0}\n", BANK_SIZE - 16)
        + ".crossbank\nstream:\n"
        + &bytes(16).repeat(4);
    let (out, _) = resolve_into(&[&text], &slots).unwrap();
    assert!(bank(&out[0], 0x42).contains("stream:"), "{}", out[0]);
}

#[test]
fn a_piece_longer_than_its_run_is_an_error() {
    let slots = [whole(0xC2), whole(0x42)];
    let text = rodata() + ".crossbank\nstream:\n" + &bytes(16).repeat(BANK_SIZE / 16 + 1);
    let error = resolve_into(&[&text], &slots).unwrap_err();
    assert!(error.contains("no free bank continues it"), "{error}");
}

#[test]
fn the_cartridge_decodes_addresses_like_exhirom() {
    assert_eq!(file_offset(0xC00000), Some(0x000000));
    assert_eq!(file_offset(0x808000), Some(0x008000));
    assert_eq!(file_offset(0xFFFFFF), Some(0x3FFFFF));
    assert_eq!(file_offset(0x400000), Some(0x400000));
    assert_eq!(file_offset(0x008000), Some(0x408000));
    assert_eq!(file_offset(0x3F8000), Some(0x7F8000));
    assert_eq!(file_offset(0x7D0000), Some(0x7D0000));
    assert_eq!(file_offset(0x7E0000), None, "the WRAM");
    assert_eq!(file_offset(0x802000), None, "the registers");
}

#[test]
fn every_slot_is_rom_and_none_overlaps() {
    let mut seen = std::collections::HashSet::new();
    for slot in slots() {
        let start = file_offset(slot.address()).expect("ROM");
        assert_eq!(
            file_offset(slot.address() + slot.size - 1),
            Some(start + slot.size - 1)
        );
        for half in (start..start + slot.size).step_by(HALF) {
            assert!(seen.insert(half), "${:06X} twice", slot.address());
            // Neither the code banks nor their copies.
            assert!(banks::MIRRORS
                .iter()
                .all(|&(a, b, _)| half != a && half != b));
            assert_ne!(
                Some(half),
                file_offset(banks::FAR2.address()),
                "the third code bank"
            );
            // Nor the low halves of `$70-$7D`, which some emulators make SRAM.
            assert!(!(0x700000..0x7E0000).contains(&half) || half & 0x8000 != 0);
        }
    }
}

#[test]
fn how_much_each_line_takes() {
    for (line, n) in [
        ("    .byte $00,$01,$02", 3),
        ("    .word $0000,$0001", 4),
        ("    .dword $00000000", 4),
        ("    .byte", 0),
        ("    .byte  ; nothing", 0),
        ("    .byte $00,$01  ; two, and a comma in the comment", 2),
        ("    .byte \"a,b\", $00", 2),
        ("label:", 0),
        ("CONSTANT = 7", 0),
        ("; a comment", 0),
        ("", 0),
        ("    .res 12", 12),
        ("    .incbin \"mapdata.bin\", 70000, 300", 300),
        ("    .incbin \"a, b.bin\", 0, 2  ; a comment", 2),
    ] {
        assert_eq!(size(line).unwrap(), n, "{line:?}");
    }
}

/// The packing counts an `.incbin` from its line and never opens the file,
/// so one without its range cannot be counted: it is an error, and not a
/// piece of nothing.
#[test]
fn an_incbin_without_its_range_is_not_counted() {
    for line in [
        "    .incbin \"mapdata.bin\"",
        "    .incbin \"mapdata.bin\", 4",
        "    .incbin \"mapdata.bin\", 4, x",
        "    .incbin mapdata.bin, 4, 2",
        "    .incbin \"\", 4, 2",
    ] {
        let error = size(line).unwrap_err();
        assert!(
            error.contains("its start and its count"),
            "{line:?}: {error}"
        );
    }
}

/// An `.incbin` is split anywhere, and the second half goes on from where
/// the first stopped: the same bytes, on both sides of the edge.
#[test]
fn an_incbin_that_does_not_fit_is_split_where_the_bank_ends() {
    let (out, _) = one(&(rodata()
        + &bytes(16).repeat(BANK_SIZE / 16 - 1)
        + &bytes(5)
        + ".crossbank
stream:
" + "    .incbin \"mapdata.bin\", 1000, 40\n"));
    let (before, after) = split_at(&out, B3);
    assert!(
        before.contains("stream:\n    .incbin \"mapdata.bin\", 1000, 11\n"),
        "{before}"
    );
    assert_eq!(
        after.split('\n').nth(1),
        Some("    .incbin \"mapdata.bin\", 1011, 29")
    );
}

/// A block bigger than a bank, as the converter writes it —one `.incbin`
/// under its label—, starts a bank and goes on into the next.
#[test]
fn an_incbin_bigger_than_a_bank_goes_on_into_the_next() {
    let text = rodata()
        + &format!(".block {}\ntexts:\n", BANK_SIZE + 32)
        + &format!("    .incbin \"mapdata.bin\", 7, {}\n", BANK_SIZE + 32);
    let (out, count) = one(&text);
    assert_eq!(count, (1, 2));
    let (b2, b3) = split_at(&out, B3);
    assert!(
        b2.contains(&format!(
            "texts:\n    .incbin \"mapdata.bin\", 7, {BANK_SIZE}\n"
        )),
        "{b2}"
    );
    assert!(
        b3.contains(&format!(
            "    .incbin \"mapdata.bin\", {}, 32",
            BANK_SIZE + 7
        )),
        "{b3}"
    );
}

#[test]
fn align_is_left_alone_but_counted() {
    // If its padding did not enter the count, every block below would be
    // packed against a shifted number.
    let (out, _) = one(&(rodata()
        + &format!(".block {0}\nbig:\n     .res {0}\n", BANK_SIZE - 1)
        + ".align 2\n.block 1\naligned:\n     .byte $00\n"));
    assert!(out.contains(".align 2"));
    // One byte is left, and with the alignment counted the one-byte one no
    // longer fits.
    assert!(out.find(B3) < out.find("aligned:"));
}

#[test]
fn a_block_outside_rodata_is_not_silent() {
    // There the packing cannot be computed, and the assembler would accept
    // the directive.
    let error = resolve(&[".segment \"TABLES\"\n.block 12\n     .byte $00\n"]).unwrap_err();
    assert!(error.contains("unresolved"), "{error}");
}

#[test]
fn a_table_without_a_block_is_not_silent() {
    // A table read with `lda f:table, x` cannot cross a bank: the index
    // carries the address to the next bank's `$0000`, which is not where the
    // packing put the rest unless the two banks continue each other. So the
    // packing **always** refuses, not only on the day the cut lands on it:
    // the error is latent.
    let error = resolve(&[&(rodata()
        + ".block 4\ncovered:\n    .word $1111,$2222\n"
        + "loose_table:\n    .word $3333,$4444\n")])
    .unwrap_err();
    assert!(error.contains("loose_table"), "{error}");
}

#[test]
fn a_block_covers_the_tables_inside_it() {
    // And a one-byte label cannot be split.
    resolve(&[&(rodata()
        + ".block 8\none:\n     .word 1,2\n"
        + "other:\n    .word 3,4\nloose:\n    .byte 5\n")])
    .unwrap();
}

#[test]
fn what_crosses_on_purpose_is_declared() {
    let (out, _) = one(&(rodata()
        + &bytes(16).repeat(BANK_SIZE / 16 - 1)
        + ".crossbank\nstream:\n"
        + &bytes(16)
        + &bytes(16)));
    let (before, after) = split_at(&out, B3);
    assert!(before.contains("stream:") && !out.contains(".crossbank"));
    // The continuation goes first in the next bank, at its `$0000`.
    assert!(after.split('\n').nth(1).unwrap().starts_with("    .byte"));
}

#[test]
fn a_chain_that_finds_only_halves_goes_first() {
    // Three whole pieces of 30000 take the two whole banks —the third does
    // not fit beside the other two, and a new bank is the first free slot,
    // which is the whole one— and the chain of 64 KB, which goes last,
    // finds only the half. With the chain first it fits: the third piece
    // goes in the half.
    let half = Slot {
        bank: 0x70,
        start: 0x8000,
        size: HALF,
    };
    let slots = [whole(0xC2), whole(0xC3), half];
    let mut text = rodata();
    for k in 0..3 {
        text += &format!(".block 30000\nw{k}:\n    .res 30000\n");
    }
    text += ".crossbank\nchain:\n";
    text += &bytes(16).repeat(BANK_SIZE / 16);
    let (out, (_, banks)) = resolve_into(&[&text], &slots).unwrap();
    assert_eq!(banks, 3);
    let (before, _) = split_at(&out[0], B3);
    assert!(
        before.contains("chain:") && !before.contains("w0:"),
        "the chain went first: {before:.200}"
    );
}

#[test]
fn what_crosses_and_fits_whole_fills_a_gap() {
    let (out, count) = one(&(rodata()
        + &format!(".block {0}\nbig:\n     .res {0}\n", BANK_SIZE - 64)
        + &format!(".block {0}\nother:\n     .res {0}\n", BANK_SIZE - 16)
        + ".crossbank\nstream:\n"
        + &bytes(16).repeat(3)));
    assert_eq!(count, (3, 2));
    let (b2, b3) = split_at(&out, B3);
    assert!(b2.contains("other:") && b3.contains("big:") && b3.contains("stream:"));
}

#[test]
fn running_it_twice_changes_nothing() {
    let text = rodata()
        + "CONSTANT = 7\n.block 64\nsmall:\n"
        + &bytes(16).repeat(4)
        + ".crossbank\nstream:\n"
        + &bytes(16).repeat(3);
    let (once, _) = one(&text);
    let (twice, count) = one(&once);
    assert_eq!(once, twice);
    assert_eq!(count, (0, 0));
}

#[test]
fn line_endings_and_blank_lines_come_back_as_they_were() {
    // The data files are rewritten in place: whatever is outside RODATA has
    // to come out byte for byte.
    let text = ".segment \"TABLES\"\r\n    .byte 1\r\n\r\n; x\n";
    let (out, _) = one(text);
    assert_eq!(out, ".segment \"TABLES\"\n    .byte 1\n\n; x\n");
}

#[test]
fn the_memory_map_puts_each_bank_in_place() {
    let text = cfg(&Placement::default());
    assert!(text.contains("CODEFF: start = $FF0000, size = $8000, fill = yes;"));
    assert!(text.contains("BANKFF: start = $FF8000, size = $8000, fill = yes;"));
    the_areas_add_up_to_the_file(&text);
    assert!(text.contains("ROM:  start = $008000, size = $7FC0, fill = yes;"));
    assert!(text.contains("BANK01: start = $018000, size = $8000, fill = yes;"));
    assert!(text.contains("BANKC2: start = $C20000, size = $10000, fill = yes;"));
    assert!(text.contains("BANK7D: start = $7D8000, size = $8000, fill = yes;"));
    assert!(!text.contains("BANK7E"), "banks $7E and $7F are the WRAM");
    assert!(
        text.contains("GRIDLO: start = $7E8000, size = $8000, type = rw, file = \"\";")
            && text.contains("GRIDHI: start = $7F8000, size = $8000, type = rw, file = \"\";"),
        "the grid's two halves are the upper halves of the WRAM banks"
    );
    assert!(
        text.contains("LOADBUF: start = $7F0000, size = $8000, type = rw, file = \"\";"),
        "the load buffer is what the grid leaves of $7F"
    );
    assert!(text.contains("GRID:     load = GRIDLO, type = bss;"));
    let stack = format!(
        "STACK: start = ${:04X}, size = ${:04X}, type = rw, file = \"\", define = yes;",
        0x2000 - banks::STACK,
        banks::STACK
    );
    assert!(
        text.contains(&stack),
        "the stack is the top of bank 0's RAM, and the reset asks the linker where"
    );
    let behind = text.find("GRIDHI:   load = GRIDHI").unwrap();
    assert!(
        text.find("GRIDTOP:  load = GRIDHI").unwrap() > behind,
        "GRID_TOP goes after the grid in its area: ld65 places them in this order"
    );
    assert!(text.contains("FAR:      load = BANK01"));
    assert!(text.contains("BANKC0: start = $C00000, size = $8000, fill = yes;"));
    assert!(text.contains("FAR2:     load = BANKC0"));
    assert!(
        !text.contains("BANKC0: load"),
        "the low half of $C0 is code, not data"
    );
    assert!(text.contains("BANKC2: load = BANKC2"));
}

/// The loose segments go in the area they were given, after the pinned one,
/// and a cartridge whose code has the whole of `$FF` has no data there.
#[test]
fn the_memory_map_takes_the_loose_code() {
    let placed = |name: &str, align, area: &str| Placed {
        segment: Segment {
            name: name.into(),
            size: 9,
            align,
        },
        area: area.into(),
    };
    let text = cfg(&Placement {
        loose: vec![
            placed("LOOSE_a", 1, "BANKC1"),
            placed("LOOSE_b", 256, "CODEFF"),
        ],
        whole_ff: true,
    });
    let pinned = text.find("FAR3:     load = BANKC1").unwrap();
    assert!(text.find("LOOSE_a: load = BANKC1, type = ro;").unwrap() > pinned);
    assert!(text.contains("LOOSE_b: load = CODEFF, type = ro, align = $100;"));
    assert!(text.contains("CODEFF: start = $FF0000, size = $FF00, fill = yes;"));
    assert!(!text.contains("BANKFF"), "{text}");
    the_areas_add_up_to_the_file(&text);
    let beside = banks::slots_beside_a_whole_ff();
    assert_eq!(beside.len(), slots().len() - 1);
    assert!(beside.iter().all(|s| s.bank != 0xFF));
}

/// The areas go in file order, and add up to the 8 MB.
fn the_areas_add_up_to_the_file(text: &str) {
    let mut offset = 0;
    let mut bank0 = None;
    for line in text.lines() {
        let Some(rest) = line.split("size = $").nth(1) else {
            continue;
        };
        let Some((hex, tail)) = rest.split_once(',') else {
            continue;
        };
        if !tail.trim_start().starts_with("fill") {
            continue;
        }
        if line.trim_start().starts_with("ROM:") {
            bank0 = Some(offset);
        }
        let start = line
            .split("start = $")
            .nth(1)
            .unwrap()
            .split(',')
            .next()
            .unwrap();
        let start = usize::from_str_radix(start, 16).unwrap();
        if line.trim_start().starts_with("BANK") && !line.contains("BANK01") {
            assert_eq!(file_offset(start), Some(offset), "{line}");
        }
        offset += usize::from_str_radix(hex, 16).unwrap();
    }
    assert_eq!(offset, banks::ROM_SIZE);
    assert_eq!(bank0, Some(0x008000), "where the console sees $80:8000");
}

// --- what does not fit, to the `.msu` ---------------------------------------

/// A piece that may go to the `.msu`: `n` bytes of `value`.
fn may_go(label: &str, n: usize, value: u8) -> String {
    format!(".msu\n.block {n}\n{label}:\n")
        + &format!("    .byte {}\n", vec![format!("${value:02X}"); n].join(","))
}

/// The packing with a `.msu` region from `start`, into `slots`.
fn with_msu(
    text: &str,
    slots: &[Slot],
    start: usize,
) -> Result<(String, banks::Packing, Option<Vec<u8>>), String> {
    let names = vec!["part.inc".to_string()];
    let (mut out, packing, spill) =
        banks::pack_with_msu(&names, &[text], slots, Some(start), &banks::no_binaries)?;
    Ok((out.remove(0), packing, spill.map(|s| s.region)))
}

#[test]
fn without_msu_required_the_mark_changes_nothing() {
    let marked = rodata() + &may_go("a", 40, 1) + &may_go("b", 30, 2);
    let plain = marked.replace(".msu\n", "");
    let slots = [whole(0xC2)];
    assert_eq!(
        resolve_into(&[&marked], &slots).unwrap(),
        resolve_into(&[&plain], &slots).unwrap()
    );
    let (_, packing, spill) = with_msu(&marked, &slots, 512).unwrap();
    assert_eq!((packing.spilled, spill.is_none()), (0, true));
}

#[test]
fn what_fits_stays_and_the_region_is_there_empty() {
    let text = "MSU_REQUIRED = 1\n".to_string() + &rodata() + &may_go("a", 40, 1);
    let (out, packing, region) = with_msu(&text, &[whole(0xC2)], 0x1_0200).unwrap();
    assert_eq!(packing.spilled, 0);
    assert!(
        out.contains("a:") && out.contains("msu_spill_signature:"),
        "{out}"
    );
    assert!(
        out.contains("MSU_SPILL_AT = $000102") && out.contains("MSU_SPILLED = 0"),
        "{out}"
    );
    assert_eq!(region.unwrap().len(), 256);
}

#[test]
fn the_largest_go_until_the_rest_fits() {
    // A half bank, and three pieces that together do not fit in it: the
    // largest goes, and only it.
    let text = "MSU_REQUIRED = 1\n".to_string()
        + &rodata()
        + &may_go("small", 1000, 1)
        + &may_go("big", 20000, 2)
        + &may_go("middle", 15000, 3)
        + ".block 100\nstays:\n"
        + &bytes(100);
    let half = [Slot {
        bank: 0xC1,
        start: 0,
        size: HALF,
    }];
    let (out, packing, region) = with_msu(&text, &half, 512).unwrap();
    assert_eq!((packing.spilled, packing.spilled_bytes), (1, 20000));
    assert!(out.contains("big = $3D0001"), "{out}");
    assert!(out.contains("small:") && out.contains("middle:") && out.contains("stays:"));
    assert!(!out.contains("big:") && !out.lines().any(|l| l.trim() == ".msu"));
    let region = region.unwrap();
    assert_eq!(region.len(), 256 + 20000_usize.div_ceil(256) * 256);
    assert!(region[256..256 + 20000].iter().all(|&b| b == 2));
    let hex: Vec<String> = region[..8].iter().map(|b| format!("${b:02X}")).collect();
    assert!(
        out.contains(&hex.join(",")),
        "the ROM gets the region's signature"
    );
}

#[test]
fn everything_goes_when_asked_and_each_from_its_unit() {
    let text = "MSU_REQUIRED = 1\nMSU_SPILL_EVERYTHING = 1\n".to_string()
        + &rodata()
        + &may_go("a", 300, 1)
        + &may_go("b", 10, 2)
        + ".block 4\nstays:\n"
        + &bytes(4);
    let (out, packing, region) = with_msu(&text, &[whole(0xC2)], 512).unwrap();
    assert_eq!(packing.spilled, 2);
    // In the order of the text: `a` takes two units.
    assert!(
        out.contains("a = $3D0001") && out.contains("b = $3D0003"),
        "{out}"
    );
    let region = region.unwrap();
    assert_eq!((region[256], region[3 * 256]), (1, 2));
    assert_eq!(region.len(), 4 * 256);
}

/// A region past 16 MB, by the zeros `MSU_SPILL_PAST_16_MB` puts first: it
/// counts in 512s because it is that long, and every unit is one whose place
/// in 256s takes more than sixteen bits.
#[test]
fn past_16_mb_the_region_counts_in_units_twice_as_large() {
    let text = "MSU_SPILL_PAST_16_MB = 1\nMSU_REQUIRED = 1\nMSU_SPILL_EVERYTHING = 1\n".to_string()
        + &rodata()
        + ".msu_last\n.block 5\nlast:\n"
        + &bytes(5)
        + &may_go("a", 600, 1)
        + &may_go("b", 10, 2)
        + ".block 4\nstays:\n"
        + &bytes(4);
    let (out, packing, region) = with_msu(&text, &[whole(0xC2)], 512).unwrap();
    assert_eq!((packing.spilled, packing.spilled_bytes), (3, 615));
    for line in [
        "MSU_SPILL_SHIFT = 1",
        "a = $3D8001",
        "b = $3D8003",
        "last = $3D8004",
        "MSU_SPILL_TAIL = $8004",
    ] {
        assert!(out.lines().any(|l| l == line), "{line}: {out}");
    }
    let region = region.unwrap();
    let at = |unit: usize| unit * 512;
    assert_eq!((region[at(0x8001)], region[at(0x8003)]), (1, 2));
    assert!(region[512..at(0x8001)].iter().all(|&b| b == 0));
    assert_eq!(region.len(), at(0x8005));
}

#[test]
fn what_does_not_fit_even_without_them_says_so() {
    let text = "MSU_REQUIRED = 1\n".to_string()
        + &rodata()
        + &may_go("a", 100, 1)
        + &format!(".block {0}\nbig:\n    .res {0}\n", BANK_SIZE);
    let error = with_msu(&text, &[whole(0xC2)], 512).err().unwrap();
    assert!(
        error.contains("does not fit") && error.contains("1 piece(s) that may go"),
        "{error}"
    );
}

#[test]
fn a_piece_that_cannot_be_turned_into_bytes_is_not_sent() {
    let text = "MSU_REQUIRED = 1\nMSU_SPILL_EVERYTHING = 1\n".to_string()
        + &rodata()
        + ".msu\n.block 2\nw:\n    .word w\n";
    let error = with_msu(&text, &[whole(0xC2)], 512).err().unwrap();
    assert!(error.contains("literal byte"), "{error}");
    let loose = rodata() + ".msu\nx:\n    .byte 1\n";
    assert!(resolve(&[&loose]).unwrap_err().contains("`.msu`"));
}

/// A piece that goes to the `.msu` leaves the ROM as bytes, and those of
/// an `.incbin` are read from its file: the packing never reads it for
/// anything else.
#[test]
fn what_goes_to_the_msu_takes_its_incbin_bytes_from_the_file() {
    let text = "MSU_REQUIRED = 1\nMSU_SPILL_EVERYTHING = 1\n".to_string()
        + &rodata()
        + ".msu\n.block 300\na:\n    .incbin \"x.bin\", 2, 296\n    .byte $01,$02,$03,$04\n"
        + ".block 4\nstays:\n    .incbin \"x.bin\", 0, 4\n";
    let file: Vec<u8> = (0..=255).cycle().take(1000).collect();
    let asked = std::cell::RefCell::new(Vec::new());
    let binaries = |k: usize, incbin: &cartridge::incbin::Incbin| {
        asked.borrow_mut().push((k, incbin.clone()));
        assert_eq!(incbin.file, "x.bin");
        Ok(file[incbin.start..incbin.start + incbin.count].to_vec())
    };
    let names = vec!["part.inc".to_string()];
    let (out, packing, spill) =
        banks::pack_with_msu(&names, &[&text], &[whole(0xC2)], Some(512), &binaries).unwrap();
    assert_eq!((packing.spilled, packing.spilled_bytes), (1, 300));
    assert_eq!(asked.borrow().len(), 1, "only the piece that went is read");
    let region = spill.unwrap().region;
    assert_eq!(region[256..256 + 296], file[2..298]);
    assert_eq!(region[256 + 296..256 + 300], [1, 2, 3, 4]);
    assert!(
        out[0].contains("stays:\n    .incbin \"x.bin\", 0, 4"),
        "{}",
        out[0]
    );
}

/// [`banks::beside`] reads an `.incbin` next to the file that writes it,
/// as `ca65` does, and says so when the range is not in it.
#[test]
fn the_incbins_are_read_next_to_their_file() {
    let dir = std::env::temp_dir().join(format!("banks-beside-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("inc")).unwrap();
    std::fs::write(dir.join("inc").join("x.bin"), [9, 8, 7, 6]).unwrap();
    let paths = [dir.join("other.inc"), dir.join("inc").join("mapdata.inc")];
    let read = banks::beside(&paths);
    let incbin = |start, count| cartridge::incbin::Incbin {
        file: "x.bin".into(),
        start,
        count,
    };
    assert_eq!(read(1, &incbin(1, 2)), Ok(vec![8, 7]));
    assert!(read(1, &incbin(3, 2)).unwrap_err().contains("has 4 bytes"));
    assert!(
        read(0, &incbin(0, 1)).is_err(),
        "not next to the other file"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_cartridge_that_needs_the_msu_and_has_none_says_so() {
    let text = "MSU_REQUIRED = 1\n".to_string() + &rodata() + &may_go("a", 4, 1);
    let names = vec!["part.inc".to_string()];
    let error = banks::pack_with_msu(&names, &[&text], &[whole(0xC2)], None, &banks::no_binaries)
        .err()
        .unwrap();
    assert!(error.contains(".msu"), "{error}");
}

// --- what goes only in the `.msu` -------------------------------------------

/// A piece that goes to the `.msu` always: `n` bytes of `value`.
fn only(label: &str, n: usize, value: u8) -> String {
    may_go(label, n, value).replacen(".msu\n", ".msu_only\n", 1)
}

#[test]
fn what_goes_only_in_the_msu_goes_without_msu_required() {
    // A cartridge that does not need the MSU-1: the `.msu_only` piece goes
    // and the `.msu` one stays, however much room there is.
    let text = rodata() + &only("font", 300, 7) + &may_go("stays", 10, 2);
    let (out, packing, region) = with_msu(&text, &[whole(0xC2)], 512).unwrap();
    assert_eq!((packing.spilled, packing.spilled_bytes), (1, 300));
    assert!(out.contains("font = $3D0001"), "{out}");
    assert!(out.contains("stays:") && !out.contains("font:"), "{out}");
    assert!(out.contains("msu_spill_signature:") && out.contains("MSU_SPILL_AT"));
    assert!(!out
        .lines()
        .any(|l| l.trim() == ".msu_only" || l.trim() == ".msu"));
    let region = region.unwrap();
    assert!(region[256..256 + 300].iter().all(|&b| b == 7));
}

#[test]
fn what_goes_only_in_the_msu_goes_before_the_halving_picks() {
    // With the MSU-1 required, the forced piece goes and the rest fits: no
    // `.msu` piece has to follow it.
    let text = "MSU_REQUIRED = 1\n".to_string()
        + &rodata()
        + &only("font", 20000, 1)
        + &may_go("big", 15000, 2)
        + &may_go("small", 1000, 3);
    let half = [Slot {
        bank: 0xC1,
        start: 0,
        size: HALF,
    }];
    let (out, packing, _) = with_msu(&text, &half, 512).unwrap();
    assert_eq!((packing.spilled, packing.spilled_bytes), (1, 20000));
    assert!(
        out.contains("font = $3D0001") && out.contains("big:"),
        "{out}"
    );
}

#[test]
fn what_goes_only_in_the_msu_and_has_no_msu_says_so() {
    let text = rodata() + &only("font", 4, 1);
    let names = vec!["part.inc".to_string()];
    let error = banks::pack_with_msu(&names, &[&text], &[whole(0xC2)], None, &banks::no_binaries)
        .err()
        .unwrap();
    assert!(error.contains(".msu_only"), "{error}");
}

/// What `.msu_last` marks goes always and after every other piece, though
/// emitted before them, into the region's tail, which the region's
/// signature leaves out: a tail of other bytes and size, the debug
/// screen's letters of another build's id, changes nothing else.
#[test]
fn what_goes_last_goes_after_the_rest_and_out_of_the_signature() {
    let last = |n: usize, value: u8| may_go("id", n, value).replacen(".msu\n", ".msu_last\n", 1);
    let text =
        |n, value| rodata() + &only("font", 300, 7) + &last(n, value) + &only("names", 10, 2);
    let (out, packing, region) = with_msu(&text(4, 1), &[whole(0xC2)], 512).unwrap();
    assert_eq!((packing.spilled, packing.spilled_bytes), (3, 314));
    for line in [
        "font = $3D0001",
        "names = $3D0003",
        "MSU_SPILL_TAIL = $0004",
        "id = $3D0004",
    ] {
        assert!(out.lines().any(|l| l == line), "{line}: {out}");
    }
    assert!(!out.lines().any(|l| l.trim() == ".msu_last"), "{out}");
    let region = region.unwrap();
    assert_eq!(region.len(), 5 * 256);
    assert_eq!(&region[4 * 256..4 * 256 + 4], &[1; 4]);
    let (other_out, _, other) = with_msu(&text(300, 9), &[whole(0xC2)], 512).unwrap();
    let other = other.unwrap();
    assert_eq!(other.len(), 6 * 256);
    assert_eq!(other[..4 * 256], region[..4 * 256]);
    let signature = |out: &str| {
        out.lines()
            .skip_while(|l| *l != "msu_spill_signature:")
            .nth(1)
            .map(str::to_string)
    };
    assert!(signature(&out).is_some(), "{out}");
    assert_eq!(signature(&other_out), signature(&out));
    // Without one the tail is the region's end.
    let (out, _, _) = with_msu(&(rodata() + &only("font", 300, 7)), &[whole(0xC2)], 512).unwrap();
    assert!(out.lines().any(|l| l == "MSU_SPILL_TAIL = $0003"), "{out}");
}

#[test]
fn without_anything_for_the_msu_there_is_no_region() {
    let text = rodata() + ".block 4\nx:\n" + &bytes(4);
    let (out, packing, region) = with_msu(&text, &[whole(0xC2)], 512).unwrap();
    assert_eq!((packing.spilled, region.is_none()), (0, true));
    assert!(!out.contains("MSU_SPILL_AT"), "{out}");
}

#[test]
fn nothing_ends_on_the_last_byte_of_the_address_space() {
    // `lda f:share_data + 4, x` over a one-byte table on `$FF:FFFF` is an
    // operand past 24 bits, and ld65 refuses to link: the last
    // `TOP_GUARD` bytes of `$FF` are left empty.
    let slots = [
        Slot {
            bank: 0xFF,
            start: 0x8000,
            size: HALF,
        },
        whole(0x42),
    ];
    let fill = HALF - banks::TOP_GUARD;
    let text = rodata()
        + &format!(".block {fill}\nbig:\n     .res {fill}\n")
        + ".block 1\ntail:\n     .byte $00\n";
    let (out, _) = resolve_into(&[&text], &slots).unwrap();
    assert!(bank(&out[0], 0xFF).contains("big:"), "{}", out[0]);
    assert!(bank(&out[0], 0x42).contains("tail:"), "{}", out[0]);
}
