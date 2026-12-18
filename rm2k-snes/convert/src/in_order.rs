//! Work that does not depend on its neighbours, done on every thread and
//! handed back, and said, in its order.

use crate::fail::Result;
use crate::stage;
use rm2k_project::log::Log;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// `f` of each of `items`, in parallel, in the order of `items`: the same
/// answers, and the same lines in the conversion's log, as a loop that did
/// one after another, up to the first that stops. `f` is asked for the ones
/// after it too, which a loop would not, and nothing of them is said.
pub fn each<'a, T: Sync, R: Send>(
    items: &'a [T],
    f: impl Fn(&'a T) -> Result<R> + Sync,
) -> Result<Vec<R>> {
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(items.len());
    let next = AtomicUsize::new(0);
    let done: Vec<_> = items.iter().map(|_| Mutex::new(None)).collect();
    // Each worker works for this conversion: its cache and its count of
    // calls; but each item says its lines into a log of its own.
    let carried = stage::carried();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(k) else { break };
                let said = Log::new();
                let answer = carried
                    .saying_into(said.clone())
                    .within(|| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(item))));
                *done[k].lock().unwrap() = Some((said, answer));
            });
        }
    });
    done.into_iter()
        .map(|d| {
            let (said, answer) = d.into_inner().unwrap().expect("every item is done");
            rm2k_project::log::out(format_args!("{}", String::from_utf8_lossy(&said.out())));
            rm2k_project::log::err(format_args!("{}", String::from_utf8_lossy(&said.err())));
            // A panic said its message into `said`, from the hook: see
            // `rm2k_project::log::panics_into_logs`.
            answer.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fail::Stop;
    use rm2k_project::outln;

    /// Each item waits for the one after it, so one after another it would
    /// never end; and the answers and the lines come in the items' order.
    #[test]
    fn the_answers_and_the_lines_keep_the_order() {
        if std::thread::available_parallelism().map_or(1, |n| n.get()) < 2 {
            return;
        }
        let (send, wait) = std::sync::mpsc::channel();
        let (send, wait) = (Mutex::new(send), Mutex::new(wait));
        let log = Log::new();
        let answers = log.during(|| {
            each(&[0, 1], |&k| {
                if k == 0 {
                    wait.lock().unwrap().recv().unwrap();
                } else {
                    send.lock().unwrap().send(()).unwrap();
                }
                outln!("item {k}");
                Ok(k * 10)
            })
        });
        assert_eq!(answers.unwrap(), [0, 10]);
        assert_eq!(log.out(), b"item 0\nitem 1\n");
    }

    /// The first that stops is the answer, and nothing after it is said.
    #[test]
    fn the_first_stop_is_the_one_that_counts() {
        let log = Log::new();
        let answers = log.during(|| {
            each(&[0, 1, 2, 3], |&k| {
                outln!("item {k}");
                if k % 2 == 1 {
                    return Err(Stop::new(format!("{k} stops")));
                }
                Ok(k)
            })
        });
        assert_eq!(answers.unwrap_err().message, "1 stops");
        assert_eq!(log.out(), b"item 0\nitem 1\n");
        assert!(each(&[] as &[i32], |&k| Ok(k)).unwrap().is_empty());
    }
}
