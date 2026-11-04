// /sunset: status and settings from chat.
fn sunset_command(game: &mut crate::game::Game<'_>, command: &str, ran: &mut bool) {
    use crate::game::sunset as s;

    let command = command.trim_start_matches('/');
    let Some(rest) = command.strip_prefix("sunset") else {
        return;
    };
    if !rest.is_empty() && !rest.starts_with(' ') {
        return;
    }
    *ran = true;
    if !game.native_on(s::ID) {
        game.native_chat("Sunset is turned off in Options > Mods.");
        return;
    }
    let mut st = s::settings();
    let lines: Vec<String> = match s::parse_cmd(rest) {
        s::Cmd::Status => {
            let g = s::with(|state| state.governor.clone());
            let workers = horizon_threads::jobs::pool().threads();
            let cap = horizon_threads::sunset_pool::cap();
            let active = if cap == 0 { workers } else { cap.min(workers) };
            let (fps, min, low) = game.native_frame_rate();
            let mut first = format!("Sunset {}: governor {}", s::VERSION, st.governor.label());
            first.push_str(&format!(
                " | chunk workers {active}/{workers} ({} held back)",
                horizon_threads::sunset_pool::waiting()
            ));
            first.push_str(&format!(
                " | stutter cuts {}, raises {} | avg frame {:.1} ms",
                g.cuts, g.raises, g.ema_ms
            ));
            let mut second = format!("FPS {fps} (min {min}, 1% low {low})");
            second.push_str(&format!(
                " | background {} | minimized {}",
                s::fps_label(st.background_fps),
                s::fps_label(st.minimized_fps),
            ));
            second.push_str(&format!(
                " | leaf culling {} | block-entity caches {}",
                s::on_off(st.leaves),
                s::on_off(st.culling)
            ));
            vec![first, second]
        }
        s::Cmd::Help => s::HELP.iter().map(|line| line.to_string()).collect(),
        s::Cmd::Governor(mode) => {
            st.governor = mode;
            vec![format!("Sunset chunk worker governor: {}", mode.label())]
        }
        s::Cmd::BackgroundFps(fps) => {
            st.background_fps = fps;
            vec![format!("Sunset background FPS: {}", s::fps_label(fps))]
        }
        s::Cmd::MinimizedFps(fps) => {
            st.minimized_fps = fps;
            vec![format!("Sunset minimized FPS: {}", s::fps_label(fps))]
        }
        s::Cmd::Culling(on) => {
            st.culling = on;
            vec![format!("Sunset block-entity caches: {}", s::on_off(on))]
        }
        s::Cmd::Leaves(on) => {
            st.leaves = on;
            vec![format!("Sunset leaf culling: {}", s::on_off(on))]
        }
        s::Cmd::Reset => {
            st = s::Settings::default();
            vec!["Sunset: settings back to their defaults.".into()]
        }
        s::Cmd::Error(error) => vec![format!("Sunset: {error}")],
    };
    if st != s::settings() {
        for (key, value) in st.entries() {
            game.native_set_setting(s::ID, key, &value);
        }
        s::with(|state| state.settings = st);
    }
    for line in lines {
        game.native_chat(&line);
    }
}
