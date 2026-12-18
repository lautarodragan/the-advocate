//! The 65816 side: a bytecode as `ca65` equates.
//!
//! `advocate build` writes these next to a cartridge's other generated
//! files every time it builds one —[`FILES`] says which and under what
//! name—, so the runtime has no number written down and no generated file
//! that can go stale. Nothing here knows what an opcode means: it is the
//! shape of the text, and the sizes are not in it, because the 65816 side
//! walks an instruction with its own code.

use crate::{events, music, Bytecode};

/// The opcodes a dispatch table has only in a cartridge where a symbol is
/// not zero: the last ones, see [`events::ONLY_WITH`].
pub type OnlyWith = &'static [(u8, &'static str)];

/// The files the runtime includes, the bytecode each one carries and, if it
/// also carries the dispatch table, which opcodes only some cartridges have
/// in it.
///
/// Only the events one has a table: `run_code` dispatches on it. The music
/// stream's reader goes by families of eight opcodes instead, and would not
/// use one.
pub const FILES: [(&str, &Bytecode, Option<OnlyWith>); 2] = [
    (
        "event_opcodes.inc",
        &events::BYTECODE,
        Some(&events::ONLY_WITH),
    ),
    ("music_opcodes.inc", &music::BYTECODE, None),
];

/// The five header lines every file carries.
fn header(name: &str) -> Vec<String> {
    vec![
        format!("; The {name} opcodes: their numbers and their layout."),
        ";".into(),
        "; Written by advocate build, at every build, from the declaration".into(),
        "; in the rm2k-snes-bytecode crate. **Do not edit:** change the".into(),
        "; declaration, and the next build writes it again.".into(),
    ]
}

/// The equates, and with `jump_table` a macro that lays down one `.addr` per
/// opcode in the order of their numbers, for an indirect `jmp (table, x)`.
///
/// The handler of `OP_SWITCH` is `op_switch`: the opcode's name in lower
/// case. That is a rule and not a field on purpose. A field would be a
/// second name to keep in step with the first, and the declaration would
/// start saying something about the reader's code; the rule says only how
/// to spell one name the declaration already has. A handler that does not
/// exist does not assemble, which is the check.
///
/// A macro and not the table itself because the equates are included where
/// the reader wants its constants, and the table has to land where the
/// reader puts its code: which segment, next to which dispatch, is the
/// reader's business.
///
/// The table needs the numbers to run from 0 with no gaps, and stops here
/// if they do not —see [`Bytecode::check_dispatch`]—. A declaration that
/// wants a table checks that in a `const`, so it does not get this far.
///
/// **The macro leaves out the last opcodes a cartridge does not carry**,
/// those of `only_with` whose symbol is zero in it, so how many entries the
/// table has is for the reader to count, where it lays it down. One whose
/// symbol is zero stays if a later one's is not: its handler is then
/// whatever the reader calls by its name.
pub fn asm(bytecode: &Bytecode, jump_table: Option<OnlyWith>) -> String {
    let mut out = header(bytecode.name);
    out.push(String::new());
    for o in bytecode.opcodes {
        out.push(format!("{:<16} = ${:02X}", o.name, o.code));
    }
    out.push(String::new());
    if let Some(only_with) = jump_table {
        bytecode.check_dispatch();
        bytecode.check_tail(only_with);
        let mut ordered: Vec<_> = bytecode.opcodes.iter().collect();
        ordered.sort_by_key(|o| o.code);
        let prefix = bytecode.name.to_uppercase();
        out.push(
            "; One `.addr` per opcode, in the order of their numbers, to expand where a".into(),
        );
        out.push(
            "; `jmp (table, x)` reads it with X = opcode * 2. Each opcode's handler is".into(),
        );
        out.push(
            "; named after it, in lower case, and a missing one does not assemble. The".into(),
        );
        out.push(
            "; last ones go only where a cartridge has what they are for, so the table's".into(),
        );
        out.push("; length is the reader's to count: a number past it must not index it.".into());
        out.push(format!(".macro {prefix}_HANDLERS"));
        for o in &ordered {
            let entry = format!("    .addr {:<20} ; ${:02X}", o.name.to_lowercase(), o.code);
            match only_with.iter().position(|(code, _)| *code == o.code) {
                None => out.push(entry),
                Some(k) => {
                    let with: Vec<String> = only_with[k..]
                        .iter()
                        .map(|(_, symbol)| format!("::{symbol} > 0"))
                        .collect();
                    out.push(format!(".if {}", with.join(" || ")));
                    out.push(entry);
                    out.push(".endif".into());
                }
            }
        }
        out.push(".endmacro".into());
        out.push(String::new());
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Arg, Opcode, Repeated, Type};

    const fn arg(name: &'static str, kind: Type, count: bool) -> Arg {
        Arg {
            name,
            kind,
            signed: false,
            count,
        }
    }

    const ITEMS: &[Arg] = &[arg("y", Type::Word, false)];

    const SAMPLE: &[Opcode] = &[
        Opcode {
            name: "OP_NONE",
            code: 0x00,
            args: &[],
            repeated: None,
        },
        Opcode {
            name: "OP_ONE",
            code: 0x01,
            args: &[arg("x", Type::Word, false)],
            repeated: None,
        },
        Opcode {
            name: "OP_MANY",
            code: 0x02,
            args: &[arg("n", Type::Byte, true)],
            repeated: Some(Repeated {
                name: "items",
                args: ITEMS,
            }),
        },
    ];

    const REVERSED: &[Opcode] = &[SAMPLE[2], SAMPLE[1], SAMPLE[0]];
    const GAPPED: &[Opcode] = &[SAMPLE[0], SAMPLE[2]];

    fn sample() -> Bytecode {
        Bytecode {
            name: "test",
            opcodes: SAMPLE,
        }
    }

    /// An invisible trailing space would show up as a diff of the `.dbg` on
    /// every build that writes it with a different version.
    #[test]
    fn no_line_ends_in_whitespace() {
        for (_, bytecode, table) in FILES {
            let text = asm(bytecode, table);
            for (n, line) in text.lines().enumerate() {
                assert_eq!(line, line.trim_end(), "line {} of {}", n + 1, bytecode.name);
            }
            assert!(text.ends_with('\n'), "no trailing newline");
        }
    }

    #[test]
    fn the_equates_are_the_names_and_the_numbers_and_nothing_else() {
        let out = asm(&sample(), None);
        assert!(out.starts_with("; The test opcodes"), "{out}");
        assert!(out.contains("\nOP_MANY          = $02\n"), "{out}");
        assert!(!out.contains(".macro"), "{out}");
        assert!(!out.contains("COUNT"), "{out}");
    }

    /// Entry k of the table is the handler of opcode k, whatever order the
    /// declaration lists them in: that is the whole contract of the table.
    #[test]
    fn the_jump_table_follows_the_numbers_and_lowercases_the_names() {
        let out = asm(
            &Bytecode {
                name: "test",
                opcodes: REVERSED,
            },
            Some(&[]),
        );
        let handlers: Vec<&str> = out
            .lines()
            .filter_map(|l| l.trim_start().strip_prefix(".addr "))
            .map(|l| l.split_whitespace().next().unwrap())
            .collect();
        assert_eq!(handlers, ["op_none", "op_one", "op_many"], "{out}");
        assert!(out.contains(".macro TEST_HANDLERS"), "{out}");
        assert!(out.trim_end().ends_with(".endmacro"), "{out}");
    }

    /// The last opcodes go only where their symbol, or a later one's, is not
    /// zero: the ones before them never move.
    #[test]
    fn the_last_opcodes_go_only_with_their_symbol() {
        let out = asm(&sample(), Some(&[(0x01, "ONES"), (0x02, "MANIES")]));
        let table = out.split_once(".macro TEST_HANDLERS\n").unwrap().1;
        assert_eq!(
            table.split_whitespace().collect::<Vec<_>>().join(" "),
            ".addr op_none ; $00 .if ::ONES > 0 || ::MANIES > 0 .addr op_one ; $01 .endif \
             .if ::MANIES > 0 .addr op_many ; $02 .endif .endmacro"
        );
    }

    #[test]
    #[should_panic(expected = "have to be the last ones; 0x01")]
    fn one_in_the_middle_cannot_be_left_out() {
        asm(&sample(), Some(&[(0x01, "ONES")]));
    }

    #[test]
    #[should_panic(expected = "nothing takes 0x01")]
    fn a_jump_table_with_a_gap_is_refused() {
        asm(
            &Bytecode {
                name: "test",
                opcodes: GAPPED,
            },
            Some(&[]),
        );
    }

    /// Without the table, the same declaration is fine: a stream with an end
    /// marker at 0xFF is a normal declaration and a pointless table.
    #[test]
    fn without_the_table_a_gap_is_fine() {
        asm(
            &Bytecode {
                name: "test",
                opcodes: GAPPED,
            },
            None,
        );
    }
}
