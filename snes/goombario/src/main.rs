//! Goombario from the command line.
//!
//! It knows nothing of where a project keeps its files: the ROM, its debug
//! file and where the sources are come in as arguments, and the exceptions
//! are in the sources, as comments on the lines they allow.

use std::path::PathBuf;
use std::process::ExitCode;

use goombario::Check;

const FOUND: u8 = 1;
const MISUSE: u8 = 2;

const USAGE: &str = "\
usage: goombario [options] ROM

Checks the 65816 code of a ROM built with ca65 and ld65, reading where each
instruction came from in the debug file ld65 writes with --dbgfile.

  --dbg FILE      the debug file (default: ROM.dbg)
  --root DIR      the directory the debug file's paths are relative to,
                  which is where ca65 ran (default: the current one)
  --only PREFIX   report only what is in source files whose path, as the
                  debug file has it, starts with PREFIX; can be repeated
  --checks LIST   which checks, comma-separated, of pull-branch, call-return,
                  stack, width and near (default: all five)
  --stats         how much each check looked at, on stderr
  --unfollowed    where the walks had to stop, on stderr

The exceptions are comments in the source, on the line they allow:
`; goombario: CHECK: why it is right`. See the README.

Exit codes: 0 nothing found; 1 findings, or annotations that are wrong or
allow nothing; 2 the call itself is wrong.";

struct Options {
    rom: PathBuf,
    dbg: Option<PathBuf>,
    root: PathBuf,
    only: Vec<String>,
    checks: Vec<Check>,
    stats: bool,
    unfollowed: bool,
}

fn options(args: Vec<String>) -> Result<Options, String> {
    let mut o = Options {
        rom: PathBuf::new(),
        dbg: None,
        root: PathBuf::from("."),
        only: Vec::new(),
        checks: vec![
            Check::PullBranch,
            Check::CallReturn,
            Check::Stack,
            Check::Width,
            Check::Near,
        ],
        stats: false,
        unfollowed: false,
    };
    let mut rom = None;
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("{} needs a value", name));
        match a.as_str() {
            "--dbg" => o.dbg = Some(value("--dbg")?.into()),
            "--root" => o.root = value("--root")?.into(),
            "--only" => o.only.push(value("--only")?),
            "--checks" => {
                o.checks = value("--checks")?
                    .split(',')
                    .map(|c| {
                        Check::from_name(c.trim()).ok_or_else(|| format!("{:?} is not a check", c))
                    })
                    .collect::<Result<_, _>>()?
            }
            "--stats" => o.stats = true,
            "--unfollowed" => o.unfollowed = true,
            "-h" | "--help" => return Err(String::new()),
            s if s.starts_with("--") => return Err(format!("unknown option {}", s)),
            _ if rom.is_none() => rom = Some(PathBuf::from(a)),
            _ => return Err("only one ROM".into()),
        }
    }
    o.rom = rom.ok_or("which ROM?")?;
    Ok(o)
}

fn main() -> ExitCode {
    let o = match options(std::env::args().skip(1).collect()) {
        Ok(o) => o,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("goombario: {}", e);
            }
            eprintln!("{}", USAGE);
            return ExitCode::from(MISUSE);
        }
    };
    let dbg = o.dbg.clone().unwrap_or_else(|| {
        let mut p = o.rom.clone().into_os_string();
        p.push(".dbg");
        p.into()
    });
    let program = match goombario::load(&o.rom, &dbg, &o.root) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("goombario: {}", e);
            return ExitCode::from(MISUSE);
        }
    };
    let mut wrong = 0;
    // What the checks stand on: if these are not empty, a finding can be
    // missing or made up, so they count as findings.
    let wanted =
        |file: &str| o.only.is_empty() || o.only.iter().any(|p| file.starts_with(p.as_str()));
    for m in program.missing_sources() {
        println!(
            "{}: the source cannot be read, so the widths after it are unknown",
            m
        );
        wrong += 1;
    }
    for (file, u) in &program.undecoded {
        if wanted(file) {
            println!("{}", u);
            wrong += 1;
        }
    }
    let (reports, stats) = goombario::lint(&program, &o.root);
    let reports = reports
        .into_iter()
        .filter(|r| o.checks.contains(&r.check) && wanted(&r.file))
        .collect();
    let (annotations, malformed) = goombario::annotations(&program, &o.root, wanted);
    for m in &malformed {
        println!("{}", m);
        wrong += 1;
    }
    let (left, unused) = goombario::apply_exceptions(reports, &annotations);
    for r in &left {
        println!(
            "{}:{}: {}: in `{}`, `{}`: {}.\n    if it is right: {}",
            r.file,
            r.line,
            r.check.name(),
            r.routine,
            r.text,
            r.message,
            r.allow_line()
        );
        wrong += 1;
    }
    for a in &unused {
        if o.checks.contains(&a.check) {
            println!(
                "{}:{}: this annotation allows nothing on line {}: `goombario: {}: {}`",
                a.file,
                a.line,
                a.covers,
                a.check.name(),
                a.why
            );
            wrong += 1;
        }
    }
    if o.stats {
        let w = &stats.width;
        eprintln!(
            "instructions {}, pulls {}, entries {}, calls walked {}, returns reached {}, \
             places a walk stopped {}",
            stats.instructions,
            stats.pulls,
            stats.entries,
            stats.calls,
            stats.returns_checked,
            stats.unfollowed.len()
        );
        eprintln!(
            "widths: immediates {} decided ({} wrong), {} not; other width-dependent \
             instructions {} decided ({} wrong), {} not; calls {} decided ({} wrong), {} not",
            w.immediates_known,
            w.immediates_wrong,
            w.immediates_unknown,
            w.others_known,
            w.others_wrong,
            w.others_unknown,
            w.calls_known,
            w.calls_wrong,
            w.calls_unknown
        );
        let disagree = program.width_disagreements();
        eprintln!(
            "immediates whose size the source's widths do not explain: {}",
            disagree.len()
        );
        for d in disagree.iter().take(20) {
            eprintln!("    {}", d);
        }
    }
    if o.unfollowed {
        for (addr, why) in &stats.unfollowed {
            let place = program
                .insns
                .get(addr)
                .and_then(|i| program.place(i))
                .map(|(f, l)| format!("{}:{}", f, l))
                .unwrap_or_else(|| format!("${:06X}", addr));
            eprintln!("{}: in `{}`: {}", place, program.routine(*addr), why);
        }
    }
    if wrong > 0 {
        ExitCode::from(FOUND)
    } else {
        ExitCode::SUCCESS
    }
}
