// Sunset's row in Options > Mods.
fn sunset_list(mods: &mut Vec<horizon_client::mod_api::NativeMod>) {
    use crate::game::sunset as s;

    mods.push(horizon_client::mod_api::NativeMod {
        id: s::ID.into(),
        title: format!("Sunset {}", s::VERSION),
        description: "Smoother frames: chunk workers behind the render thread, an adaptive chunk-worker governor and background FPS caps.".into(),
        keys: Vec::new(),
    });
}
