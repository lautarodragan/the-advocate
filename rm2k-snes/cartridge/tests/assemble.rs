//! What the assembling does besides calling `ca65` + `ld65`: which
//! sources a ROM is made of, which files are the generated ones, and
//! refusing when one is shadowed. The checksum and the symbols are tested
//! next to their code.

use std::fs;
use std::path::{Path, PathBuf};

use cartridge::assemble::{assemble, generated, object_key, sources, write_bytecodes, Failure};

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("assemble")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn sources_are_the_included_s_files_not_the_generated_ones() {
    let dir = scratch("sources");
    fs::write(
        dir.join("main.s"),
        ".include \"event_opcodes.inc\"\n.include \"shop.s\"\n\
         ; .include \"quoted.s\" in a comment does not count\n",
    )
    .unwrap();
    fs::write(dir.join("shop.s"), ".include \"prices.s\"\n").unwrap();
    fs::write(dir.join("prices.s"), "").unwrap();
    let main = dir.join("main.s");
    assert_eq!(
        sources(&main).unwrap(),
        [main.clone(), dir.join("shop.s"), dir.join("prices.s")]
    );
}

#[test]
fn the_generated_files_are_the_ones_found_in_the_include_directory() {
    let dir = scratch("generated");
    let runtime = dir.join("runtime");
    let build = dir.join("build");
    fs::create_dir_all(&runtime).unwrap();
    fs::create_dir_all(&build).unwrap();
    // In the order the assembler reads them, from any `.s` of the tree.
    fs::write(
        runtime.join("main.s"),
        ".include \"opcodes.inc\"\n.include \"music.inc\"\n.include \"rest.s\"\n",
    )
    .unwrap();
    fs::write(runtime.join("rest.s"), ".include \"maps.inc\"\n").unwrap();
    fs::write(runtime.join("opcodes.inc"), "").unwrap();
    fs::write(build.join("music.inc"), "").unwrap();
    fs::write(build.join("maps.inc"), "").unwrap();
    assert_eq!(
        generated(&runtime.join("main.s"), &build).unwrap(),
        [build.join("music.inc"), build.join("maps.inc")]
    );
}

#[test]
fn refuses_a_generated_file_next_to_the_source() {
    // `ca65` would read it before the build's, without a warning. And it
    // refuses before touching anything: nothing is packed or linked.
    let dir = scratch("shadowed");
    let build = dir.join("build");
    fs::create_dir_all(&build).unwrap();
    fs::write(dir.join("main.s"), ".include \"mapdata.inc\"\n").unwrap();
    fs::write(dir.join("mapdata.inc"), "stale").unwrap();
    fs::write(build.join("mapdata.inc"), ".segment \"RODATA\"\n").unwrap();
    let result = assemble(
        &dir.join("main.s"),
        &build,
        &build.join("x.sfc"),
        None,
        &dir,
        None,
    );
    match result {
        Err(Failure::Message(message)) => {
            assert!(message.contains("mapdata.inc"), "{message}");
            assert!(message.contains("another build's data"), "{message}");
        }
        other => panic!("it had to refuse, and gave {other:?}"),
    }
    assert!(!build.join("memory.cfg").exists());
    assert_eq!(
        fs::read_to_string(build.join("mapdata.inc")).unwrap(),
        ".segment \"RODATA\"\n"
    );
}

#[test]
fn the_bytecodes_are_generated_files_too() {
    // Written into the include directory, they are found there like the
    // converter's files; and a stale copy next to the source, where they
    // lived until 2026-10-02, is refused like any other.
    let dir = scratch("bytecodes");
    let build = dir.join("build");
    fs::create_dir_all(&build).unwrap();
    fs::write(
        dir.join("main.s"),
        ".include \"event_opcodes.inc\"\n.include \"music_opcodes.inc\"\n",
    )
    .unwrap();
    write_bytecodes(&build).unwrap();
    assert_eq!(
        generated(&dir.join("main.s"), &build).unwrap(),
        [
            build.join("event_opcodes.inc"),
            build.join("music_opcodes.inc")
        ]
    );
    let events = fs::read_to_string(build.join("event_opcodes.inc")).unwrap();
    assert!(events.contains("\nOP_DONE          = $00\n"), "{events}");
    assert!(events.contains(".macro EVENT_HANDLERS"), "{events}");

    fs::write(dir.join("music_opcodes.inc"), "stale").unwrap();
    let message = generated(&dir.join("main.s"), &build).unwrap_err();
    assert!(message.contains("music_opcodes.inc"), "{message}");
}

/// Two worktrees assemble the same runtime and the same data from different
/// places: `ca65`'s object is the same, so its key has to be too. And a
/// change in anything `ca65` reads —a source, a generated file, the
/// binary— is another key.
#[test]
fn the_object_key_is_what_ca65_reads_not_where() {
    let dir = scratch("object_key");
    let ca65 = dir.join("ca65");
    fs::write(&ca65, "an assembler").unwrap();
    let mut keys = Vec::new();
    for (side, data, code) in [
        ("one", "maps", "lda #0"),
        ("two", "maps", "lda #0"),
        ("three", "other maps", "lda #0"),
        ("four", "maps", "lda #1"),
    ] {
        let runtime = dir.join(side).join("runtime");
        let build = dir.join(side).join("build").join(side);
        fs::create_dir_all(&runtime).unwrap();
        fs::create_dir_all(&build).unwrap();
        fs::write(
            runtime.join("main.s"),
            ".include \"mapdata.inc\"\n.include \"rest.s\"\n",
        )
        .unwrap();
        fs::write(runtime.join("rest.s"), code).unwrap();
        fs::write(build.join("mapdata.inc"), data).unwrap();
        keys.push(object_key(&ca65, &runtime.join("main.s"), &build).unwrap());
    }
    assert_eq!(keys[0], keys[1]);
    assert_ne!(keys[0], keys[2]);
    assert_ne!(keys[0], keys[3]);
    fs::write(&ca65, "another assembler").unwrap();
    let runtime = dir.join("one").join("runtime");
    let build = dir.join("one").join("build").join("one");
    assert_ne!(
        keys[0],
        object_key(&ca65, &runtime.join("main.s"), &build).unwrap()
    );
}

/// The data blocks' bytes are in `mapdata.bin`, and `mapdata.inc` names
/// only a range of it: a build whose bytes changed and whose ranges did not
/// has the same `.inc`. If the key were only the `.inc`, that build would
/// take the object of the bytes before, and the ROM would carry them.
#[test]
fn the_object_key_reads_what_the_incbins_include() {
    let dir = scratch("object_key_incbin");
    let ca65 = dir.join("ca65");
    fs::write(&ca65, "an assembler").unwrap();
    let runtime = dir.join("runtime");
    let build = dir.join("build");
    fs::create_dir_all(&runtime).unwrap();
    fs::create_dir_all(&build).unwrap();
    fs::write(runtime.join("main.s"), ".include \"mapdata.inc\"\n").unwrap();
    fs::write(
        build.join("mapdata.inc"),
        "maps:\n    .incbin \"mapdata.bin\", 0, 2\n",
    )
    .unwrap();
    let key = || object_key(&ca65, &runtime.join("main.s"), &build).unwrap();
    fs::write(build.join("mapdata.bin"), [1, 2]).unwrap();
    let before = key();
    assert_eq!(before, key());
    fs::write(build.join("mapdata.bin"), [1, 3]).unwrap();
    assert_ne!(before, key(), "the same .inc with other bytes");
}

/// `ca65` opens an `.incbin` first from where it runs and only then next
/// to the `.inc` that names it: one in the root would go into the ROM
/// instead of the build's, without a word. Refused before packing or
/// linking anything, like a shadowed `.inc`.
#[test]
fn refuses_an_incbin_that_ca65_would_find_in_the_root() {
    let dir = scratch("shadowed_incbin");
    let build = dir.join("build");
    fs::create_dir_all(&build).unwrap();
    fs::write(dir.join("main.s"), ".include \"mapdata.inc\"\n").unwrap();
    fs::write(
        build.join("mapdata.inc"),
        ".segment \"RODATA\"\nmaps:\n    .incbin \"mapdata.bin\", 0, 1\n",
    )
    .unwrap();
    fs::write(build.join("mapdata.bin"), [1]).unwrap();
    fs::write(dir.join("mapdata.bin"), [2]).unwrap();
    let result = assemble(
        &dir.join("main.s"),
        &build,
        &build.join("x.sfc"),
        None,
        &dir,
        None,
    );
    match result {
        Err(Failure::Message(message)) => {
            assert!(message.contains("mapdata.bin"), "{message}");
            assert!(message.contains("other data"), "{message}");
        }
        other => panic!("it had to refuse, and gave {other:?}"),
    }
    assert!(!build.join("memory.cfg").exists());
}

/// The generated files' literal data goes to a `.bin` beside each, and the
/// ROM is the same: the same bytes, at the same place, from text or from
/// the `.bin`. And a file that has nothing left to take is not touched.
#[test]
fn the_data_goes_to_a_binary_and_the_rom_is_the_same() {
    use cartridge::assemble::which;
    use cartridge::incbin::extract;
    if which("ca65").is_none() || which("ld65").is_none() {
        eprintln!("skipped: ca65 and ld65 are not on the PATH");
        return;
    }
    let dir = scratch("extract");
    let mut roms = Vec::new();
    for side in ["text", "binary"] {
        let build = dir.join(side);
        fs::create_dir_all(&build).unwrap();
        fs::write(
            dir.join("main.s"),
            ".p816\n.include \"mapdata.inc\"\n.include \"musicdata.inc\"\n\
             .segment \"CODE\"\n  rts\n\
             .segment \"HEADER\"\n  .res 28\n  .word $FFFF\n  .word $0000\n",
        )
        .unwrap();
        let block = |label: &str, n: usize, from: u8| {
            let mut out = format!(".block {n}\n{label}:\n");
            let bytes: Vec<u8> = (0..n).map(|k| from.wrapping_add(k as u8)).collect();
            for line in bytes.chunks(16) {
                let hex: Vec<String> = line.iter().map(|b| format!("${b:02X}")).collect();
                out += &format!("    .byte {}\n", hex.join(","));
            }
            out
        };
        // Bigger than a bank, so that the packing splits an `.incbin`; and
        // in two files, so that it moves one into the other.
        fs::write(
            build.join("mapdata.inc"),
            ".segment \"RODATA\"\n".to_string()
                + &block("small", 3, 1)
                + &block("maps", 70000, 7)
                + ".block 3\npointer:\n    .byte <(maps), >(maps), ^(maps)\n",
        )
        .unwrap();
        fs::write(
            build.join("musicdata.inc"),
            ".segment \"RODATA\"\n".to_string() + &block("songs", 300, 200),
        )
        .unwrap();
        if side == "binary" {
            assert!(extract(&build.join("mapdata.inc")).unwrap());
            let date = fs::metadata(build.join("mapdata.inc")).unwrap().modified();
            assert!(
                !extract(&build.join("mapdata.inc")).unwrap(),
                "a second time"
            );
            assert_eq!(
                date.unwrap(),
                fs::metadata(build.join("mapdata.inc"))
                    .unwrap()
                    .modified()
                    .unwrap()
            );
            let inc = fs::read_to_string(build.join("mapdata.inc")).unwrap();
            assert!(
                inc.contains("maps:\n    .incbin \"mapdata.bin\", 0, 70000\n"),
                "{inc}"
            );
            assert!(inc.contains("small:\n    .byte $01,$02,$03\n"), "{inc}");
        } else {
            // The text side is assembled as it is: nothing taken out.
            let text = |name: &str| fs::read_to_string(build.join(name)).unwrap();
            let (inc, music) = (text("mapdata.inc"), text("musicdata.inc"));
            fs::write(
                build.join("mapdata.inc"),
                inc.replace(".byte $", ".byte  $"),
            )
            .unwrap();
            fs::write(
                build.join("musicdata.inc"),
                music.replace(".byte $", ".byte  $"),
            )
            .unwrap();
        }
        assemble(
            &dir.join("main.s"),
            &build,
            &build.join("game.sfc"),
            None,
            &dir,
            None,
        )
        .unwrap();
        roms.push(fs::read(build.join("game.sfc")).unwrap());
    }
    assert!(dir.join("binary").join("musicdata.bin").is_file());
    assert!(!dir.join("text").join("mapdata.bin").exists());
    assert!(roms[0] == roms[1], "the two ROMs differ");
}

/// An object from the cache names, in its debug info, the files of the
/// build that assembled it first: the generated ones by their absolute path
/// in that build's directory, and every one with that build's dates. `ld65`
/// passes that on to the `.dbg`, where a debugger looks for the sources. So
/// the `.dbg` of a build served from the cache has to be the one `ca65`
/// itself would have given in this build.
#[test]
fn a_cached_object_gives_the_dbg_a_fresh_one_gives() {
    use cartridge::assemble::which;
    if which("ca65").is_none() || which("ld65").is_none() {
        eprintln!("skipped: ca65 and ld65 are not on the PATH");
        return;
    }
    let dir = scratch("cached_dbg");
    let cache = dir.join("cache");
    let mut dbgs = Vec::new();
    // Two worktrees, each with its tools' checkout and its game's build,
    // the first one with older files: other paths, other dates. The second
    // assembles twice, from the cache and without it.
    for (side, cached) in [("one", true), ("two", true), ("two", false)] {
        let root = dir.join(side).join("tools");
        let runtime = root.join("runtime");
        let build = dir.join(side).join("game").join("build");
        if !runtime.exists() {
            fs::create_dir_all(&runtime).unwrap();
            fs::create_dir_all(&build).unwrap();
            fs::write(
                runtime.join("main.s"),
                ".p816\n.include \"mapdata.inc\"\n.include \"rest.s\"\n",
            )
            .unwrap();
            // The header carries the checksum's placeholders, which the build
            // checks.
            fs::write(
                runtime.join("rest.s"),
                ".segment \"CODE\"\n  rts\n\
                 .segment \"HEADER\"\n  .res 28\n  .word $FFFF\n  .word $0000\n",
            )
            .unwrap();
            // With a data block as the converter writes it, which the
            // assembling takes into `mapdata.bin`: the `.dbg` names that
            // like a source.
            fs::write(
                build.join("mapdata.inc"),
                ".segment \"CODE\"\n  nop\n.segment \"RODATA\"\n.block 6\nmaps:\n    \
                 .byte $09,$08,$07,$06,$05,$04\n",
            )
            .unwrap();
            if side == "one" {
                let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
                for file in [
                    runtime.join("main.s"),
                    runtime.join("rest.s"),
                    build.join("mapdata.inc"),
                ] {
                    let file = fs::File::options().write(true).open(file).unwrap();
                    file.set_modified(old).unwrap();
                }
            }
        }
        let date = |p: &Path| fs::metadata(p).unwrap().modified().unwrap();
        let before = date(&build.join("mapdata.inc"));
        let binary_before = fs::metadata(build.join("mapdata.bin"))
            .ok()
            .map(|m| m.modified().unwrap());
        let hit = assemble(
            &runtime.join("main.s"),
            &build,
            &build.join("game.sfc"),
            None,
            &root,
            cached.then_some(cache.as_path()),
        )
        .unwrap();
        assert_eq!(hit, side == "two" && cached, "{side}");
        // The packing leaves a generated file it does not change as it
        // was, date included: the date is in the `.dbg`, so a build that
        // rewrote it would give the next build's `.dbg` another one. The
        // fresh build finds it already packed by the cached one.
        if side == "two" && !cached {
            assert_eq!(
                before,
                date(&build.join("mapdata.inc")),
                "the build rewrote mapdata.inc"
            );
            assert_eq!(
                binary_before,
                Some(date(&build.join("mapdata.bin"))),
                "the build rewrote mapdata.bin"
            );
        }
        dbgs.push(fs::read_to_string(build.join("game.sfc.dbg")).unwrap());
    }
    let files = |dbg: &str| -> Vec<String> {
        dbg.lines()
            .filter(|l| l.starts_with("file\t"))
            .map(String::from)
            .collect()
    };
    assert!(
        files(&dbgs[2])
            .iter()
            .any(|l| l.contains("name=\"runtime/rest.s\"")),
        "the test is not looking at the runtime: {}",
        dbgs[2]
    );
    assert!(
        files(&dbgs[2])
            .iter()
            .any(|l| l.contains("mapdata.bin\",size=6,")),
        "the test is not looking at the data's bytes: {}",
        dbgs[2]
    );
    assert_eq!(files(&dbgs[1]), files(&dbgs[2]));
    assert_eq!(dbgs[1], dbgs[2]);
}

/// A loose segment goes in the bank with most room; where the code does not
/// fit in the three it takes the upper half of `$FF`, and the data that was
/// in it goes elsewhere. With the data in the way and without it, the ROM
/// carries every byte, and `space` says what is left.
#[test]
fn the_loose_code_goes_where_there_is_room() {
    use cartridge::dbg::symbols_of;
    use cartridge::space::measure;
    let dir = scratch("loose");
    fs::write(dir.join("header.s"), ".align 32768\n").unwrap();
    // The fast whole banks full, so that one more piece lands in `$FF`.
    let whole: String = (0xC2..=0xFE)
        .map(|b| format!(".block 65536\nbank_{b:x}:\n    .res 32768\n    .res 32768\n"))
        .collect();
    let small = ".block 2\nsmall:\n    .byte $12,$34\n";
    let build = |name: &str, data: &str, loose: usize| {
        let build = dir.join(name);
        fs::create_dir_all(&build).unwrap();
        fs::write(
            dir.join("main.s"),
            format!(
                ".p816\n.include \"mapdata.inc\"\n.segment \"CODE\"\n  rts\n\
                 .segment \"FAR2\"\n  .res 32000, 1\n\
                 .segment \"FAR3\"\n  .res 31000, 1\n\
                 .segment \"FAR4\"\n  .res 32700, 1\n\
                 .segment \"LOOSE_a\"\nloose_a:\n  .byte $A5\n  .res {}, 2\n\
                 .segment \"LOOSE_b\"\nloose_b:\n  .byte $5A\n  .res 699, 2\n\
                 .segment \"HEADER\"\n  .res 28\n  .word $FFFF\n  .word $0000\n",
                loose - 1
            ),
        )
        .unwrap();
        fs::write(
            build.join("mapdata.inc"),
            format!(".segment \"RODATA\"\n{data}"),
        )
        .unwrap();
        let sfc = build.join("game.sfc");
        assemble(&dir.join("main.s"), &build, &sfc, None, &dir, None).unwrap();
        let symbols = symbols_of(&build.join("game.sfc.dbg")).unwrap();
        let rom = fs::read(&sfc).unwrap();
        for (label, byte) in [("loose_a", 0xA5), ("loose_b", 0x5A), ("small", 0x12)] {
            let at = cartridge::banks::file_offset(symbols[label] as usize).unwrap();
            assert_eq!(rom[at], byte, "{name}: {label}");
        }
        let at = |label: &str| symbols[label];
        (
            (at("loose_a"), at("loose_b"), at("small")),
            measure(&sfc, &dir).unwrap(),
        )
    };

    // It fits: `$FF`'s upper half stays data, used or not.
    let (at, space) = build("fits", small, 1000);
    assert_eq!(at, (0xC10000 + 31000, 0xC00000 + 32000, 0xC20000));
    assert_eq!(
        (space.bank_far2, space.bank_far3, space.bank_far4),
        (68, 768, 68)
    );
    assert_eq!(space.loose_room, 68 + 0x8000 - 0x100);
    let banks = space.banks;
    let (at, space) = build("full", &(whole.clone() + small), 1000);
    assert_eq!(at.2, 0xFF8000, "the last fast slot");
    assert_eq!((space.loose_room, space.banks), (768, banks));

    // It does not, by one byte more than `$C1` has.
    let (at, space) = build("grown", small, 1769);
    assert_eq!(at, (0xFF0000 + 32700, 0xFF0000 + 32700 + 1769, 0xC20000));
    assert_eq!(space.banks, banks - 1);
    assert_eq!(space.bank_far4, 0xFF00 - 32700 - 1769 - 700);
    assert_eq!(space.loose_room, space.bank_far4);

    // And the data was there: it goes to the next slot, a slow one.
    let (at, space) = build("moved", &(whole + small), 1769);
    assert_eq!(at, (0xFF0000 + 32700, 0xFF0000 + 32700 + 1769, 0x420000));
    assert_eq!((space.banks, space.slow), (banks - 1, 1));
}
