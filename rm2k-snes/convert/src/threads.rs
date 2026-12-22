//! Work of a conversion done over the machine's threads, handed back in
//! order.
//!
//! **One count of threads for all of it**, the machine's: the maps are
//! prepared in parallel, and each map's big pictures too, one work inside
//! the other. With threads of its own each, a machine of sixteen would have
//! run up to sixteen maps by sixteen pictures. Here whoever asks works on
//! its own thread, and takes others only while the count has some free; and
//! it asks again before each piece, so a map with seventy pictures takes in
//! the threads the other maps leave as they end.

use crate::stage;
use rm2k_project::log::Log;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::Scope;

/// What a piece of work said and answered, or the panic that ended it.
pub struct Done<T> {
    said: Log,
    answer: std::thread::Result<T>,
}

impl<T> Done<T> {
    /// The answer, its lines said in this thread's log first; a panic goes
    /// on from here. It said its message into the piece's lines, from the
    /// hook: see `rm2k_project::log::panics_into_logs`.
    pub fn said(self) -> T {
        rm2k_project::log::out(format_args!(
            "{}",
            String::from_utf8_lossy(&self.said.out())
        ));
        rm2k_project::log::err(format_args!(
            "{}",
            String::from_utf8_lossy(&self.said.err())
        ));
        self.answer
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }
}

/// The threads that can still be started: the machine's, less the one that
/// asks.
fn free() -> &'static AtomicUsize {
    static FREE: OnceLock<AtomicUsize> = OnceLock::new();
    FREE.get_or_init(|| {
        AtomicUsize::new(std::thread::available_parallelism().map_or(1, |n| n.get()) - 1)
    })
}

/// One of the free threads, given back when it is dropped.
struct Taken(&'static AtomicUsize);

impl Taken {
    fn one(free: &'static AtomicUsize) -> Option<Taken> {
        free.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_sub(1))
            .ok()
            .map(|_| Taken(free))
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::AcqRel);
    }
}

/// `work` of each number below `count`, in the order of the numbers. All of
/// them are done, whatever one answers or if it panics, and each says its
/// lines into a log of its own, for [`Done::said`]. Each works for this
/// thread's conversion: its cache, its count of calls.
pub fn each<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<Done<T>> {
    each_with(free(), count, work)
}

fn each_with<T: Send>(
    free: &'static AtomicUsize,
    count: usize,
    work: impl Fn(usize) -> T + Sync,
) -> Vec<Done<T>> {
    let carried = stage::carried();
    let next = AtomicUsize::new(0);
    let done: Vec<Mutex<Option<Done<T>>>> = (0..count).map(|_| Mutex::new(None)).collect();
    let one = |k: usize| {
        let said = Log::new();
        let answer = carried
            .saying_into(said.clone())
            .within(|| catch_unwind(AssertUnwindSafe(|| work(k))));
        *done[k].lock().unwrap() = Some(Done { said, answer });
    };
    std::thread::scope(|scope| turns(scope, free, &next, count, &one));
    done.into_iter()
        .map(|d| d.into_inner().unwrap().unwrap())
        .collect()
}

/// One thread's turns: a piece after another while there are any, and
/// before each, another thread if one is free and there is a piece for it.
fn turns<'scope, 'env>(
    scope: &'scope Scope<'scope, 'env>,
    free: &'static AtomicUsize,
    next: &'scope AtomicUsize,
    count: usize,
    one: &'scope (dyn Fn(usize) + Sync),
) {
    loop {
        let k = next.fetch_add(1, Ordering::Relaxed);
        if k >= count {
            return;
        }
        if k + 1 < count {
            if let Some(taken) = Taken::one(free) {
                scope.spawn(move || {
                    let _taken = taken;
                    turns(scope, free, next, count, one);
                });
            }
        }
        one(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rm2k_project::outln;
    use std::time::Duration;

    fn threads(n: usize) -> &'static AtomicUsize {
        Box::leak(Box::new(AtomicUsize::new(n)))
    }

    /// The answers and the lines come in order, whoever ended first.
    #[test]
    fn what_each_answers_and_says_comes_in_order() {
        let log = Log::new();
        let answers: Vec<usize> = log.during(|| {
            each_with(threads(3), 8, |k| {
                std::thread::sleep(Duration::from_millis(8 - k as u64));
                outln!("piece {k}");
                k * k
            })
            .into_iter()
            .map(Done::said)
            .collect()
        });
        assert_eq!(answers, [0, 1, 4, 9, 16, 25, 36, 49]);
        let lines: String = (0..8).map(|k| format!("piece {k}\n")).collect();
        assert_eq!(log.out(), lines.as_bytes());
    }

    /// Work inside work takes from the same count: never more at once than
    /// the free ones and the one that asks. And the inner work goes on
    /// with the threads the outer ones leave: all but the first one's,
    /// which waits for the rest without giving its place to anyone.
    #[test]
    fn work_inside_work_shares_the_threads() {
        let free = threads(3);
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let most_inside = AtomicUsize::new(0);
        each_with(free, 6, |outer| {
            let inside = AtomicUsize::new(0);
            // The last of the outer ones is the long one.
            let inner = if outer == 5 { 30 } else { 1 };
            each_with(free, inner, |_| {
                let running = now.fetch_add(1, Ordering::SeqCst) + 1;
                most.fetch_max(running, Ordering::SeqCst);
                let here = inside.fetch_add(1, Ordering::SeqCst) + 1;
                most_inside.fetch_max(here, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(5));
                inside.fetch_sub(1, Ordering::SeqCst);
                now.fetch_sub(1, Ordering::SeqCst);
            });
        });
        assert!(most.load(Ordering::SeqCst) <= 4);
        assert!(most_inside.load(Ordering::SeqCst) >= 3);
        assert_eq!(free.load(Ordering::SeqCst), 3);
    }

    /// A piece that panics does not stop the others, and goes on panicking
    /// where its answer is asked for.
    #[test]
    fn a_panic_waits_for_its_turn() {
        let free = threads(2);
        let done = each_with(free, 4, |k| {
            assert_ne!(k, 1, "piece one");
            k
        });
        let answers: Vec<_> = done
            .into_iter()
            .map(|d| catch_unwind(AssertUnwindSafe(|| d.said())).ok())
            .collect();
        assert_eq!(answers, [Some(0), None, Some(2), Some(3)]);
        assert_eq!(free.load(Ordering::SeqCst), 2);
    }
}
