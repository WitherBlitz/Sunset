// The frame-rate limit about to hold the window: Sunset caps it in the
// background (Horizon keeps the lower of every limit).
fn sunset_framerate(
    game: &crate::game::Game<'_>,
    focused: bool,
    minimized: bool,
    in_world: bool,
    limit: &mut i32,
) {
    use crate::game::sunset as s;

    // Benchmarks and horizon-ctl run without focus on purpose: leave their pace.
    if !game.native_on(s::ID) || game.options.benchmark.is_some() || game.control.is_some() {
        return;
    }
    if let Some(cap) = s::background_fps(&s::settings(), focused, minimized, in_world) {
        *limit = (*limit).min(cap);
    }
}
