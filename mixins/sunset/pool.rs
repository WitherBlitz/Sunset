// Sunset's side of the shared worker pool, added to horizon-threads as
// `horizon_threads::sunset_pool`.
//
// The cap: the window's render thread says, once a frame, how many workers may
// take new jobs (`set_cap`; 0 lets all of them). A pool worker passes `gate`
// before it chooses its next job (a HEAD hook on `jobs::choose`): workers whose
// index is at or above the cap wait there instead. No job is dropped or
// reordered: the workers under the cap take every queued job in the pool's own
// order. A job that is running is never interrupted.
//
// Why: on a laptop whose CPU and integrated GPU share one power and memory
// budget, every worker turning out chunks at once takes clock speed and memory
// bandwidth from the GPU, and frames stall behind it (measured on a Core Ultra 7
// 155U: 13 workers against 6 halved the 1% lows).

use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Workers that may take new jobs; 0: every worker.
static CAP: AtomicUsize = AtomicUsize::new(0);
/// Workers waiting at the gate now.
static WAITING: AtomicUsize = AtomicUsize::new(0);
/// How long a held-back worker sleeps before it looks at the cap again.
const RECHECK: Duration = Duration::from_millis(4);
/// The name the pool gives its workers (`horizon-worker-<i>`, jobs::pool).
const WORKER_PREFIX: &str = "horizon-worker-";

pub fn set_cap(cap: usize) {
    CAP.store(cap, Ordering::Relaxed);
}

pub fn cap() -> usize {
    CAP.load(Ordering::Relaxed)
}

/// Workers held back at the gate right now.
pub fn waiting() -> usize {
    WAITING.load(Ordering::Relaxed)
}

thread_local! {
    // None: not looked up yet; Some(None): not one of the pool's workers.
    static INDEX: Cell<Option<Option<usize>>> = const { Cell::new(None) };
}

/// The calling thread's index in the process's pool, if it is one of its workers.
fn worker_index() -> Option<usize> {
    INDEX.with(|cell| {
        if let Some(index) = cell.get() {
            return index;
        }
        let index = std::thread::current()
            .name()
            .and_then(|name| name.strip_prefix(WORKER_PREFIX))
            .and_then(|i| i.parse::<usize>().ok());
        cell.set(Some(index));
        index
    })
}

/// Whether a worker with this index may take a job under this cap.
pub fn may_run(index: usize, cap: usize) -> bool {
    cap == 0 || index < cap
}

/// Called by a pool worker before it chooses a job: returns at once unless the
/// cap holds this worker back, then waits until it no longer does. The worker
/// holds no lock here.
pub fn gate() {
    let Some(index) = worker_index() else {
        return;
    };
    if may_run(index, cap()) {
        return;
    }
    WAITING.fetch_add(1, Ordering::Relaxed);
    while !may_run(index, cap()) {
        std::thread::sleep(RECHECK);
    }
    WAITING.fetch_sub(1, Ordering::Relaxed);
}

/// Windows: put the calling helper thread at below-normal priority, as Linux puts
/// helpers 10 nice levels behind (`behind_server` does nothing on Windows), so
/// the render and server threads, already above normal, get a core first.
#[cfg(windows)]
pub fn lower_current() -> bool {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };
    // SAFETY: GetCurrentThread's pseudo handle needs no closing.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) != 0 }
}

#[cfg(not(windows))]
pub fn lower_current() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cap_holds_back_the_higher_workers() {
        assert!(may_run(0, 0) && may_run(12, 0));
        assert!(may_run(0, 6) && may_run(5, 6));
        assert!(!may_run(6, 6) && !may_run(12, 6));
    }

    #[test]
    fn only_pool_workers_wait() {
        // The test thread isn't a pool worker: a cap never holds it.
        set_cap(1);
        gate();
        set_cap(0);
        let held = std::thread::Builder::new()
            .name("horizon-worker-3".into())
            .spawn(|| {
                set_cap(2);
                let t = std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(30));
                    set_cap(0);
                });
                let start = std::time::Instant::now();
                gate();
                t.join().unwrap();
                start.elapsed()
            })
            .unwrap()
            .join()
            .unwrap();
        assert!(held >= Duration::from_millis(25));
        assert_eq!(waiting(), 0);
    }
}
