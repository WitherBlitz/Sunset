// A section's instance with the UV step its mesh was encoded with (greedy.rs).
fn sunset_section_instance(origin: [f32; 3], fade: u32, visibility: f32) -> [f32; 4] {
    crate::mesher::sunset_greedy::section_instance(origin, fade, visibility)
}
