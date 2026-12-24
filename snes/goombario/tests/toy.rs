//! Each check, on toy programs assembled and linked here with `ca65` and
//! `ld65`. Without them on the PATH these tests fail, saying what is missing
//! and where it is built from: a test that passed without assembling anything
//! would look, in the summary, the same as one that checked (taro's,
//! 2026-12-05).

use std::path::{Path, PathBuf};
use std::process::Command;

use goombario::allow::Annotation;
use goombario::{Check, Report};

/// Two banks of 32 KB, one after the other in the file: `CODE` in bank 0
/// and `FAR` in bank 1, like a LoROM cartridge, and `BESIDE` after `FAR`.
const CONFIG: &str = r#"
MEMORY {
    ROM0: start = $008000, size = $7FE0, fill = yes, file = %O;
    VEC:  start = $00FFE0, size = $0020, fill = yes, file = %O;
    ROM1: start = $018000, size = $8000, fill = yes, file = %O;
}
SEGMENTS {
    CODE:    load = ROM0, type = ro;
    VECTORS: load = VEC, type = ro;
    FAR:     load = ROM1, type = ro;
    BESIDE:  load = ROM1, type = ro, optional = yes;
}
"#;

const HEADER: &str = ".p816\n.smart\n.segment \"CODE\"\n.a8\n.i16\n";

/// Fails, saying how to get it, when `name` is not on the PATH.
fn tool(name: &str) {
    if Command::new(name).arg("--version").output().is_err() {
        panic!(
            "{name} is not on the PATH: these tests assemble and link toy programs \
             with cc65's ca65 and ld65. Build them from https://github.com/cc65/cc65 \
             (`make bin`; CI's workflow pins the commit) and put its `bin/` on the PATH."
        );
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("goombario-test-{}-{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Assembles and links `source`, and lints it.
fn lint(name: &str, source: &str) -> Vec<Report> {
    lint_annotated(name, source).0
}

/// The same, and the annotations in the source with the ones that are
/// wrong.
fn lint_annotated(name: &str, source: &str) -> (Vec<Report>, Vec<Annotation>, Vec<String>) {
    tool("ca65");
    tool("ld65");
    let dir = scratch(name);
    // `main` is where the reset vector points: the walks start from it.
    let vectors = ".segment \"VECTORS\"\n.res 28\n.addr main\n.res 2\n";
    std::fs::write(
        dir.join("toy.s"),
        format!("{}{}{}", HEADER, source, vectors),
    )
    .unwrap();
    std::fs::write(dir.join("toy.cfg"), CONFIG).unwrap();
    let run = |cmd: &mut Command| {
        let out = cmd.current_dir(&dir).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    run(Command::new("ca65").args(["-g", "-o", "toy.o", "toy.s"]));
    run(Command::new("ld65").args([
        "-C",
        "toy.cfg",
        "--dbgfile",
        "toy.sfc.dbg",
        "-o",
        "toy.sfc",
        "toy.o",
    ]));
    let program = goombario::load(&dir.join("toy.sfc"), &dir.join("toy.sfc.dbg"), &dir).unwrap();
    assert!(program.undecoded.is_empty(), "{:?}", program.undecoded);
    assert!(
        program.missing_sources().is_empty(),
        "{:?}",
        program.missing_sources()
    );
    let (reports, _) = goombario::lint(&program, &dir);
    let (annotations, wrong) = goombario::annotations(&program, &dir, |_| true);
    let _ = std::fs::remove_dir_all(&dir);
    (reports, annotations, wrong)
}

fn found(reports: &[Report], check: Check) -> Vec<(String, String)> {
    let mut v: Vec<_> = reports
        .iter()
        .filter(|r| r.check == check)
        .map(|r| (r.routine.clone(), r.text.clone()))
        .collect();
    v.sort();
    v
}

fn pair(routine: &str, text: &str) -> (String, String) {
    (routine.to_string(), text.to_string())
}

#[test]
fn a_branch_on_what_a_pull_left() {
    let r = lint(
        "pull",
        r#"
.proc main
    jsr after_compare
    jsr compares_again
    jsr carry_survives
    jsr after_plp
    stp
.endproc
.proc after_compare
    phy
    lda $10
    cmp #3
    ply
    sep #$20
    sta $12
    beq done            ; Z is the ply's, not the cmp's
    nop
done:
    rts
.endproc
.proc compares_again
    phy
    ply
    cpy #0
    beq :+
    nop
:   rts
.endproc
.proc carry_survives
    pha
    cmp #3
    pla
    bcs :+              ; pla does not touch C
    nop
:   rts
.endproc
.proc after_plp
    php
    lda $10
    plp
    bne :+              ; plp sets every flag
    nop
:   rts
.endproc
"#,
    );
    assert_eq!(
        found(&r, Check::PullBranch),
        vec![
            pair("after_compare", "beq done"),
            pair("after_plp", "bne :+")
        ]
    );
}

#[test]
fn a_routine_comes_back_the_way_it_was_entered() {
    let r = lint(
        "calls",
        r#"
.proc main
    jsl far_with_rts
    jsr near_with_rtl
    jsl near_l
    jsl tail
    stp
.endproc
.proc near_with_rtl
    nop
    rtl
.endproc
.proc near
    nop
    rts
.endproc
; The `_l` entry: `jsr` to the routine and `rtl`.
.proc near_l
    jsr near
    rtl
.endproc
; A tail jump: the `rtl` that ends it is `ends_far`'s.
.proc tail
    nop
    jmp ends_far
.endproc
.proc ends_far
    rtl
.endproc
.segment "FAR"
.proc far_with_rts
    nop
    rts
.endproc
"#,
    );
    assert_eq!(
        found(&r, Check::CallReturn),
        vec![pair("far_with_rts", "rts"), pair("near_with_rtl", "rtl")]
    );
}

#[test]
fn what_a_routine_pushes_it_pulls() {
    let r = lint(
        "stack",
        r#"
.proc main
    jsr leaves_one
    jsr takes_one
    jsr on_one_path
    jsr balanced
    jsr counted_loop
    jsr bank_trick
    stp
.endproc
.proc leaves_one
    pha
    rts
.endproc
.proc takes_one
    pla
    rts
.endproc
.proc on_one_path
    phx
    lda $10
    beq out
    plx
    rts
out:
    rts
.endproc
; 16-bit pushes and pulls inside a php/plp, and the widths come back.
.proc balanced
    php
    rep #$30
    pha
    phx
    plx
    pla
    plp
    pha
    pla
    rts
.endproc
; How many bytes a loop pushes depends on X: not followed, not a finding.
.proc counted_loop
    ldx #3
each:
    pha
    dex
    bpl each
    pla
    pla
    pla
    pla
    rts
.endproc
; Two bytes with `pea`, one at a time with `plb`.
.proc bank_trick
    phb
    pea $7E7E
    plb
    plb
    plb
    rts
.endproc
"#,
    );
    assert_eq!(
        found(&r, Check::Stack),
        vec![
            pair("leaves_one", "rts"),
            pair("on_one_path", "rts"),
            pair("takes_one", "pla")
        ]
    );
}

#[test]
fn widths_against_what_the_source_declares() {
    let r = lint(
        "widths",
        r#"
.proc main
    jsr comes_back_wide
    lda #1              ; assembled for A8, run with A16
    sep #$20
    jsr wants_wide      ; called with A8
    rep #$20
.a16
    jsr wants_wide
    sep #$20
.a8
    jsr sets_its_own
    jsr comes_back_wide
.a16                    ; declared, so this one is right
    lda #2
    sep #$20
.a8
    stp
.endproc
.proc comes_back_wide
    rep #$20
.a16
    rts
.endproc
.a16
.proc wants_wide
    sta $10
    rts
.endproc
.a8
; It does not matter how it is entered: it sets A before using it.
.proc sets_its_own
    rep #$20
.a16
    lda #$1234
    sep #$20
.a8
    rts
.endproc
"#,
    );
    assert_eq!(
        found(&r, Check::Width),
        vec![pair("main", "jsr wants_wide"), pair("main", "lda #1")]
    );
}

#[test]
fn widths_inside_a_macro_follow_its_body() {
    let r = lint(
        "macro",
        r#"
.macro WIDEN
    rep #$20
.a16
    lda #$1234
    sep #$20
.a8
.endmacro
.proc main
    WIDEN
    lda #1
    stp
.endproc
"#,
    );
    assert!(r.is_empty(), "{:?}", r);
}

/// `ca65` assembles one branch of an `.if` and skips the other whole, its
/// width directives too: the branch not taken does not change the widths
/// of the one taken, nor of what follows. The test game's `tl_glyph_hi`,
/// without the debug screen, read the taken `.else` under the skipped
/// branch's `.a8` (2026-11-20).
#[test]
fn widths_follow_the_branch_of_an_if_that_is_assembled() {
    let r = lint(
        "if-else",
        r#"
SKIPPED = 0
TAKEN = 1
.proc main
    rep #$20
.a16
.if ::SKIPPED
    sep #$20
.a8
.else
    lda #$1234
    and #$0007
.endif
    sta $10
.if ::TAKEN
    sep #$20
.a8
.else
    nop
.endif
    lda #1
    stp
.endproc
"#,
    );
    assert!(r.is_empty(), "{:?}", r);
}

/// Two pulls and a branch on each: `one`'s on the line, `two`'s with the
/// annotation above it. `ANNOTATION_ONE` and `ANNOTATION_TWO` are replaced
/// by each test.
const ANNOTATED: &str = r#"
.proc main
    jsr one
    jsr two
    stp
.endproc
.proc one
    pha
    pla
    beq :+              ANNOTATION_ONE
    nop
:   rts
.endproc
.proc two
    pha
    pla
    ANNOTATION_TWO
    ; and the why goes on
    bne :+
    nop
:   rts
.endproc
"#;

fn annotated(name: &str, one: &str, two: &str) -> (Vec<Report>, Vec<Annotation>, Vec<String>) {
    lint_annotated(
        name,
        &ANNOTATED
            .replace("ANNOTATION_ONE", one)
            .replace("ANNOTATION_TWO", two),
    )
}

#[test]
fn an_annotation_allows_its_line_or_the_next_with_code() {
    let (r, list, wrong) = annotated(
        "allow",
        "; goombario: pull-branch: the pulled value is the one it means",
        "; goombario: pull-branch: the same, from above",
    );
    assert_eq!(found(&r, Check::PullBranch).len(), 2, "{:?}", r);
    assert!(wrong.is_empty(), "{:?}", wrong);
    let (left, unused) = goombario::apply_exceptions(r, &list);
    assert!(left.is_empty(), "{:?}", left);
    assert!(unused.is_empty(), "{:?}", unused);
}

#[test]
fn an_annotation_without_its_why_is_wrong_and_allows_nothing() {
    let (r, list, wrong) = annotated(
        "allow-why",
        "; goombario: pull-branch:",
        "; goombario: pull-branch",
    );
    assert_eq!(wrong.len(), 2, "{:?}", wrong);
    assert!(list.is_empty(), "{:?}", list);
    let (left, _) = goombario::apply_exceptions(r, &list);
    assert_eq!(left.len(), 2, "{:?}", left);
}

#[test]
fn an_annotation_for_another_check_allows_nothing_and_is_said() {
    let (r, list, wrong) = annotated(
        "allow-other",
        "; goombario: stack: not this check",
        "; nothing",
    );
    assert!(wrong.is_empty(), "{:?}", wrong);
    let (left, unused) = goombario::apply_exceptions(r, &list);
    assert_eq!(
        found(&left, Check::PullBranch),
        vec![pair("one", "beq :+"), pair("two", "bne :+")]
    );
    assert_eq!(unused.len(), 1);
    assert_eq!(unused[0].check, Check::Stack);
}

#[test]
fn an_annotation_that_allows_nothing_is_said() {
    // On `nop`, which nothing flags.
    let (r, list, wrong) = lint_annotated(
        "allow-stale",
        &ANNOTATED
            .replace("    nop\n:   rts\n.endproc\n.proc two", "    nop                 ; goombario: pull-branch: stale\n:   rts\n.endproc\n.proc two")
            .replace("ANNOTATION_ONE", "; goombario: pull-branch: why")
            .replace("ANNOTATION_TWO", "; goombario: pull-branch: why"),
    );
    assert!(wrong.is_empty(), "{:?}", wrong);
    let (left, unused) = goombario::apply_exceptions(r, &list);
    assert!(left.is_empty(), "{:?}", left);
    assert_eq!(unused.len(), 1, "{:?}", unused);
    assert_eq!(unused[0].why, "stale");
}

#[test]
fn data_without_a_type_in_the_debug_file_is_not_code() {
    // `.res` and `.dword` get no type in the debug file. Read as code, three
    // zeros are a `brk` and a half, and the `.dword` a `jsl` to `wrong`.
    let r = lint(
        "data",
        r#"
.proc main
    stp
.endproc
    .res 3
    .dword $00808522
    .byte $00
.proc wrong
    pha
    rts
.endproc
"#,
    );
    assert!(r.is_empty(), "{:?}", r);
}

#[test]
fn the_root_is_where_the_debug_file_names_are_from() {
    // Nothing to assemble: only that a missing source is said, not ignored.
    let dir = scratch("root");
    let dbg = "version\tmajor=2,minor=0\nfile\tid=0,name=\"nowhere.s\",size=1,mtime=0x0,mod=0\nmod\tid=0,name=\"x.o\",file=0\n";
    std::fs::write(dir.join("x.dbg"), dbg).unwrap();
    std::fs::write(dir.join("x.sfc"), [0u8; 16]).unwrap();
    let program = goombario::load(&dir.join("x.sfc"), &dir.join("x.dbg"), Path::new(&dir)).unwrap();
    assert_eq!(program.missing_sources().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_return_address_pushed_by_the_routine_is_a_jump() {
    // `far` calls `near`, which ends in `rts`, by pushing where that `rts`
    // goes —`back_l`'s `rtl`, in bank 0— and where that `rtl` goes —`back`,
    // here— and jumping. Neither return is `far`'s, and the walk goes on
    // after `back`: the `lda #1` there is assembled for A8 and `near`
    // leaves A16, which only a walk that came back would see.
    let r = lint(
        "pushed-return",
        r#"
.proc main
    jsl far
    jsl leaves_one
    stp
.endproc
.proc near
    rep #$20
.a16
    rts
.endproc
.proc back_l
    rtl
.endproc
.a8
.segment "FAR"
.proc far
    phk
    per back - 1
    pea .loword(back_l - 1)
    jml near
back:
    lda #1
    sep #$20
    rtl
.endproc
; The same with a byte of its own left on the stack: its `rtl` is then the
; routine's own, with that byte still there.
.proc leaves_one
    pha
    phk
    per back - 1
    pea .loword(back_l - 1)
    jml near
back:
    sep #$20
    rtl
.endproc
"#,
    );
    assert_eq!(found(&r, Check::CallReturn), vec![]);
    assert_eq!(found(&r, Check::Stack), vec![pair("leaves_one", "rtl")]);
    assert_eq!(found(&r, Check::Width), vec![pair("far", "lda #1")]);
}

#[test]
fn a_routine_that_drops_its_return_address_returns_from_its_caller() {
    // `hook`, called with `jsl` from the top of `near`, either comes back or
    // takes its own three bytes off and leaves through an `rts` in bank 0:
    // that `rts` is `near`'s. The same in sixteen bits with `tsc`/`tcs`. A
    // caller entered with `jsl`, or with a byte of its own still pushed, is
    // wrong, and the finding goes on its call; and two bytes off a `jsl` are
    // not its return address.
    let r = lint(
        "drop",
        r#"
.proc main
    jsr near
    jsr near16
    jsl entered_long
    jsr pushed
    jsl half
    stp
.endproc
.proc near
    jsl hook
    nop
    rts
.endproc
.proc near16
    jsl hook16
    nop
    rts
.endproc
.proc entered_long
    jsl hook
    rtl
.endproc
.proc pushed
    pha
    jsl hook
    pla
    rts
.endproc
.proc near_rts
    rts
.endproc
.segment "FAR"
.proc hook
    lda $10
    bne mine
    rtl
mine:
    pla
    pla
    pla
    lda #1
    jml near_rts
.endproc
.proc hook16
    rep #$20
.a16
    lda $10
    bne mine
    sep #$20
.a8
    rtl
.a16
mine:
    tsc
    clc
    adc #3
    tcs
    sep #$20
.a8
    jml near_rts
.endproc
.proc half
    pla
    pla
    jml near_rts
.endproc
"#,
    );
    assert_eq!(
        found(&r, Check::CallReturn),
        vec![pair("entered_long", "jsl hook")]
    );
    assert_eq!(
        found(&r, Check::Stack),
        vec![pair("half", "pla"), pair("pushed", "jsl hook")]
    );
}

#[test]
fn an_annotation_on_a_line_this_program_does_not_assemble_is_not_judged() {
    // A program that assembles a routine only in some builds: where it does
    // not, its annotations have no finding to allow, and are not stale for
    // that. One on a line that never assembles anything still is.
    let (r, list, wrong) = lint_annotated(
        "allow-unassembled",
        r#"
.proc main
    stp
.endproc
.ifdef NOT_IN_THIS_ONE
.proc sometimes
    pha
    pla
    beq :+              ; goombario: pull-branch: the pulled value
    nop
:   rts
.endproc
.endif
    ; goombario: pull-branch: on a directive, which is never code
.a8
"#,
    );
    assert!(r.is_empty(), "{:?}", r);
    assert!(wrong.is_empty(), "{:?}", wrong);
    let (_, unused) = goombario::apply_exceptions(r, &list);
    assert_eq!(unused.len(), 1, "{:?}", unused);
    assert_eq!(unused[0].why, "on a directive, which is never code");
}

#[test]
fn a_near_jump_stays_in_its_segment() {
    let r = lint(
        "near",
        r#"
.proc main
    jsl far
    jsl beside
    jsr other_bank      ; assembles, links, and lands in bank 0
    stp
.endproc
.segment "FAR"
.proc far
    jsr own
    jsr beside_near     ; the same bank, today
    ldx #0
    jmp (table, x)
table:
    .addr done
done:
    rtl
.endproc
.proc own
    rts
.endproc
    .res 64
.proc other_bank
    rts
.endproc
.segment "BESIDE"
.proc beside
    bra :+
:   rtl
.endproc
.proc beside_near
    rts
.endproc
"#,
    );
    assert_eq!(
        found(&r, Check::Near),
        vec![
            pair("far", "jsr beside_near"),
            pair("main", "jsr other_bank")
        ]
    );
}
