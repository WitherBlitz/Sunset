// Before a pool worker chooses its next job: the worker governor may hold it back.
fn sunset_gate() {
    crate::sunset_pool::gate();
}
