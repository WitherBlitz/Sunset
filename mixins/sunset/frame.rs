// Once a frame on the window: Sunset's settings on the first frame, the culling options
// when they should change, and the worker governor's cap for the pool.
fn sunset_frame(game: &mut crate::game::Game<'_>, elapsed: std::time::Duration) {
    use crate::game::sunset as s;
    use horizon_client::graphics::LeafCullingMode;
    use horizon_client::mesher::sunset_leaves as leaves;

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
        // Greedy mode for the whole run, before any world's sections are meshed: off under a
        // shader pack, whose shaders may not wrap UVs.
        horizon_client::mesher::sunset_greedy::choose_mode(
            on && read.greedy && game.settings.horizon.shader_pack.is_empty(),
        );
    }
    let settings = s::settings();
    let mut changed = false;

    // The block-entity caches, which Horizon leaves off by default: only the ones that are
    // off are changed, and turning the preset (or Sunset) off gives them back.
    let want = on && settings.culling;
    if want != s::with(|st| st.culling_applied) {
        let h = &mut game.settings.horizon;
        if want {
            let before = s::CullingBefore {
                saved: true,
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
        changed = true;
    }

    // Leaf culling: Horizon's hollow mode while the player's own is off, reaching across
    // section borders onto real neighbour data (leaves.rs).
    let want = on && settings.leaves;
    if want != s::with(|st| st.leaves_applied) {
        let h = &mut game.settings.horizon;
        if want {
            let switched = h.leaf_culling == LeafCullingMode::Off;
            if switched {
                h.leaf_culling = LeafCullingMode::Hollow;
            }
            s::with(|st| {
                st.leaves_switched = switched;
                st.leaves_applied = true;
            });
        } else {
            if s::with(|st| st.leaves_switched) && h.leaf_culling == LeafCullingMode::Hollow {
                h.leaf_culling = LeafCullingMode::Off;
            }
            s::with(|st| {
                st.leaves_switched = false;
                st.leaves_applied = false;
            });
        }
        changed = true;
    }
    let across = want && game.effective_leaf_culling() == LeafCullingMode::Hollow;
    let remesh = leaves::set_across(across);
    if changed {
        // Remeshes when the leaf mode changed, as the options screen does.
        game.apply_settings();
    }
    if remesh {
        game.all_sections_changed();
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
