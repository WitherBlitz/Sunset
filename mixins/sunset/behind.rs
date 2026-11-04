// A helper thread starting (pool worker, chunk loader...): on Windows, where
// `behind_server` itself does nothing, it goes to below-normal priority.
fn sunset_behind() {
    if HELPERS_BEHIND.load(std::sync::atomic::Ordering::Relaxed) {
        crate::sunset_pool::lower_current();
    }
}
