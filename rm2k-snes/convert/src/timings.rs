//! Where a conversion's time went: the wall time of each of its phases,
//! how many of the stages' answers each one found in the cache, and the
//! map requests Wally took longest over. The builder adds the
//! assembling's phases, writes it all at the end of `converter.log` and
//! says the dearest in the cartridge's line.
//!
//! An `Instant` at each phase's boundary and one around each of Wally's
//! requests, and two counters a stage call: nothing inside a stage. Until
//! 2026-12-04 a build printed no times, and finding out why a cold build
//! of Vampires Dawn took 35 minutes took spans patched in by hand.

use crate::stage;
use std::time::{Duration, Instant};

/// How many of Wally's dearest requests the log names.
const SLOWEST: usize = 5;

/// One phase, and the stage answers asked during it: `cached` of `asked`
/// came from the cache. A phase without stages, or one that keeps its
/// own cache —the music's volume ceilings, `ca65`'s object—, says it in
/// [`Phase::cached`] or not at all.
#[derive(Clone, Debug)]
pub struct Phase {
    pub name: &'static str,
    pub took: Duration,
    pub asked: usize,
    pub cached: usize,
}

/// One of Wally's requests: which map, and how it went.
#[derive(Clone, Debug)]
pub struct Request {
    pub what: String,
    pub took: Duration,
    pub cached: bool,
}

/// What the conversion measured, in order.
#[derive(Clone, Debug, Default)]
pub struct Timings {
    pub phases: Vec<Phase>,
    /// Wally's requests, dearest first, at most [`SLOWEST`].
    pub slowest: Vec<Request>,
}

/// Times the phases of the conversion running on this thread, one after
/// another: each [`Clock::next`] closes the one running.
pub struct Clock {
    timings: Timings,
    name: &'static str,
    since: Instant,
    calls: (usize, usize),
}

impl Clock {
    pub fn start(name: &'static str) -> Clock {
        Clock {
            timings: Timings::default(),
            name,
            since: Instant::now(),
            calls: stage::calls(),
        }
    }

    /// Closes the running phase and starts `name`.
    pub fn next(&mut self, name: &'static str) {
        let calls = stage::calls();
        self.timings.phases.push(Phase {
            name: self.name,
            took: self.since.elapsed(),
            asked: calls.0 - self.calls.0,
            cached: calls.1 - self.calls.1,
        });
        self.name = name;
        self.since = Instant::now();
        self.calls = calls;
    }

    /// Wally's requests, each with what it was: the dearest of those the
    /// cache did not answer are kept, which on a warm build are none.
    pub fn requests(&mut self, mut requests: Vec<Request>) {
        requests.retain(|r| !r.cached);
        requests.sort_by_key(|r| std::cmp::Reverse(r.took));
        requests.truncate(SLOWEST);
        self.timings.slowest = requests;
    }

    /// Closes the running phase.
    pub fn finish(mut self) -> Timings {
        self.next("");
        self.timings
    }
}

impl Phase {
    /// What the cache gave it, if it asked for anything.
    pub fn cached(&self) -> Option<String> {
        gave(self.asked, self.cached)
    }
}

/// What the cache gave, of `asked` answers.
fn gave(asked: usize, cached: usize) -> Option<String> {
    match (asked, cached) {
        (0, _) => None,
        (1, 1) => Some("from the cache".into()),
        (1, 0) => Some("not from the cache".into()),
        (a, c) if a == c => Some(format!("all {a} answers from the cache")),
        (a, 0) => Some(format!("none of {a} answers from the cache")),
        (a, c) => Some(format!("{c} of {a} answers from the cache")),
    }
}

impl Timings {
    /// A phase measured outside the conversion: the assembling's.
    /// `cached` is whether its answer came from a cache of its own.
    pub fn push(&mut self, name: &'static str, took: Duration, cached: Option<bool>) {
        let (asked, cached) = match cached {
            None => (0, 0),
            Some(c) => (1, usize::from(c)),
        };
        self.phases.push(Phase {
            name,
            took,
            asked,
            cached,
        });
    }

    pub fn total(&self) -> Duration {
        self.phases.iter().map(|p| p.took).sum()
    }

    /// The section at the end of `converter.log`: every phase, and
    /// Wally's dearest requests.
    pub fn section(&self) -> String {
        let width = self.phases.iter().map(|p| p.name.len()).max().unwrap_or(0);
        let mut out = format!("Where the time went: {}\n", seconds(self.total()));
        for p in &self.phases {
            let note = p.cached().map(|c| format!("  {c}")).unwrap_or_default();
            out += &format!("  {:width$}  {:>8}{note}\n", p.name, seconds(p.took),);
        }
        if !self.slowest.is_empty() {
            out += "Wally's dearest maps:\n";
            let width = self.slowest.iter().map(|r| r.what.len()).max().unwrap_or(0);
            for r in &self.slowest {
                out += &format!("  {:width$}  {:>8}\n", r.what, seconds(r.took));
            }
        }
        out
    }

    /// The cartridge's line at the end of the build: the total, the three
    /// dearest phases, each saying whether the cache gave it, and what the
    /// cache gave of every answer asked —on a warm build, the dearest are
    /// what it does not keep—.
    pub fn line(&self) -> String {
        let mut dearest: Vec<&Phase> = self.phases.iter().collect();
        dearest.sort_by_key(|p| std::cmp::Reverse(p.took));
        let said: Vec<String> = dearest
            .iter()
            .take(3)
            .map(|p| {
                let cached = if p.asked > 0 && p.asked == p.cached {
                    " (from the cache)"
                } else {
                    ""
                };
                format!("{} {}{cached}", p.name, clock(p.took))
            })
            .collect();
        let asked = self.phases.iter().map(|p| p.asked).sum();
        let cached = self.phases.iter().map(|p| p.cached).sum();
        let gave = gave(asked, cached)
            .map(|g| format!("; {g}"))
            .unwrap_or_default();
        format!("in {}: {}{gave}", clock(self.total()), said.join(", "))
    }
}

/// A duration as the log says it: seconds, to the tenth.
fn seconds(d: Duration) -> String {
    format!("{:.1} s", d.as_secs_f64())
}

/// A duration as the build's line says it: minutes and seconds past a
/// minute, seconds to the tenth below.
pub fn clock(d: Duration) -> String {
    let s = d.as_secs_f64();
    if s < 60.0 {
        format!("{s:.1} s")
    } else {
        let whole = s.round() as u64;
        format!("{} min {} s", whole / 60, whole % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phase(name: &'static str, secs: f64, asked: usize, cached: usize) -> Phase {
        Phase {
            name,
            took: Duration::from_secs_f64(secs),
            asked,
            cached,
        }
    }

    #[test]
    fn the_line_names_the_three_dearest_and_what_the_cache_gave() {
        let t = Timings {
            phases: vec![
                phase("reading the game", 3.2, 0, 0),
                phase("Wally's maps", 221.4, 12, 12),
                phase("the music", 88.0, 0, 0),
                phase("ca65", 43.0, 1, 0),
            ],
            slowest: vec![],
        };
        assert_eq!(
            t.line(),
            "in 5 min 56 s: Wally's maps 3 min 41 s (from the cache), \
             the music 1 min 28 s, ca65 43.0 s; 12 of 13 answers from the cache"
        );
    }

    #[test]
    fn the_section_says_every_phase_and_the_dearest_maps() {
        let t = Timings {
            phases: vec![
                phase("reading the game", 3.25, 0, 0),
                phase("Wally's maps", 221.4, 12, 3),
                phase("ca65", 43.0, 1, 1),
            ],
            slowest: vec![Request {
                what: "map 3".into(),
                took: Duration::from_secs_f64(220.0),
                cached: false,
            }],
        };
        assert_eq!(
            t.section(),
            "Where the time went: 267.6 s\n\
             \x20 reading the game     3.2 s\n\
             \x20 Wally's maps       221.4 s  3 of 12 answers from the cache\n\
             \x20 ca65                43.0 s  from the cache\n\
             Wally's dearest maps:\n\
             \x20 map 3   220.0 s\n"
        );
    }
}
