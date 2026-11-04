// A click on Sunset's settings page: the next choice, saved at once.
fn sunset_click(game: &mut crate::game::Game<'_>, mod_id: &str, button: usize) {
    use crate::game::sunset as s;

    if mod_id != s::ID {
        return;
    }
    let mut st = s::settings();
    match button {
        0 => st.governor = st.governor.next(),
        1 => st.background_fps = s::next_background_fps(st.background_fps),
        2 => st.minimized_fps = s::next_minimized_fps(st.minimized_fps),
        3 => st.greedy = !st.greedy,
        4 => st.leaves = !st.leaves,
        5 => st.culling = !st.culling,
        _ => return,
    }
    for (key, value) in st.entries() {
        game.native_set_setting(s::ID, key, &value);
    }
    s::with(|state| state.settings = st);
}
