// The buttons of Sunset's settings page (Options > Mods > Sunset > Settings).
fn sunset_settings(mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::sunset as s;

    if mod_id != s::ID {
        return;
    }
    let st = s::settings();
    buttons.push(format!("Chunk worker governor: {}", st.governor.label()));
    buttons.push(format!("Background FPS: {}", s::fps_label(st.background_fps)));
    buttons.push(format!("Minimized FPS: {}", s::fps_label(st.minimized_fps)));
    buttons.push(format!(
        "Culling preset: {}",
        if st.culling { "On" } else { "Off" }
    ));
}
