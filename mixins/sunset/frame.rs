// Once a frame on the window: Sunset's settings on the first frame, the culling
// preset when it should change, and the worker governor's cap for the pool.
fn sunset_frame(game: &mut crate::game::Game<'_>, elapsed: std::time::Duration) {
    use crate::game::sunset as s;
    use horizon_client::graphics::LeafCullingMode;

    // Only a window draws frames; a server thread's game has no say.
    if !game.native_window() {
        return;
    }
    let on = game.native_on(s::ID);
    if !s::with(|st| st.loaded) {
        let read = s::Settings::read(|key| game.native_setting(s::ID, key));
        s::with(|st| {
            st.settings = read;
            st.loaded = true;
        });
    }
    let settings = s::settings();

    // The culling preset: Horizon's own culling, which it leaves off by default
    // to look exactly like vanilla. Only settings that are off are changed, and
    // turning the preset (or Sunset) off gives them back.
    let want = on && settings.culling;
    if want != s::with(|st| st.culling_applied) {
        let h = &mut game.settings.horizon;
        if want {
            let before = s::CullingBefore {
                saved: true,
                leaf_off: h.leaf_culling == LeafCullingMode::Off,
                caches: [
                    h.cache_shulker_boxes,
                    h.cache_signs,
                    h.cache_decorated_pots,
                    h.cache_bells,
                    h.cache_chests,
                    h.cache_banners,
                    h.cache_copper_golem_statues,
                ],
            };
            if before.leaf_off {
                // Leaves enclosed by leaves draw opaque: the canopy looks the
                // same from outside, and the GPU skips their alpha-tested layers.
                h.leaf_culling = LeafCullingMode::Solid;
            }
            h.cache_shulker_boxes = true;
            h.cache_signs = true;
            h.cache_decorated_pots = true;
            h.cache_bells = true;
            h.cache_chests = true;
            h.cache_banners = true;
            h.cache_copper_golem_statues = true;
            s::with(|st| {
                st.culling_before = before;
                st.culling_applied = true;
            });
        } else {
            let before = s::with(|st| st.culling_before);
            if before.saved {
                if before.leaf_off {
                    h.leaf_culling = LeafCullingMode::Off;
                }
                [
                    h.cache_shulker_boxes,
                    h.cache_signs,
                    h.cache_decorated_pots,
                    h.cache_bells,
                    h.cache_chests,
                    h.cache_banners,
                    h.cache_copper_golem_statues,
                ] = before.caches;
            }
            s::with(|st| st.culling_applied = false);
        }
        // Remeshes when the leaf mode changed, as the options screen does.
        game.apply_settings();
    }

    // The worker governor.
    let workers = horizon_threads::jobs::pool().threads();
    let mode = if on {
        settings.governor
    } else {
        s::GovernorMode::Off
    };
    let playing = game.native_playing();
    let now = s::now();
    let frame_ms = elapsed.as_secs_f32() * 1000.0;
    let cap = s::with(|st| st.governor.frame(mode, workers, playing, now, frame_ms));
    horizon_threads::sunset_pool::set_cap(cap);
}
