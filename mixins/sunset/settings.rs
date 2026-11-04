// The buttons of Sunset's settings page (Options > Mods > Sunset > Settings).
fn sunset_settings(mod_id: &str, buttons: &mut Vec<String>) {
    use crate::game::sunset as s;

    if mod_id != s::ID {
        return;
    }
    let st = s::settings();
    let running = horizon_client::mesher::sunset_greedy::enabled();
    buttons.push(format!("Chunk worker governor: {}", st.governor.label()));
    buttons.push(format!("Background FPS: {}", s::fps_label(st.background_fps)));
    buttons.push(format!("Minimized FPS: {}", s::fps_label(st.minimized_fps)));
    buttons.push(if st.greedy == running {
        format!("Greedy meshing: {}", s::on_off(st.greedy))
    } else {
        format!("Greedy meshing: {} (after a restart)", s::on_off(st.greedy))
    });
    buttons.push(format!("Leaf culling (across sections): {}", s::on_off(st.leaves)));
    buttons.push(format!("Block-entity caches: {}", s::on_off(st.culling)));
}
