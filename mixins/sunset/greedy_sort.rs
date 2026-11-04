// Before a section's solid quads are sorted by facing: in greedy mode, merge the faces that
// draw the same pixels (greedy.rs). The compact layout can't hold greedy mode's UVs, so its
// tints, which no longer line up with merged quads, go: the section keeps its vertices.
fn sunset_greedy_sort(mesh: &mut SectionMesh) {
    if crate::mesher::sunset_greedy::enabled() {
        crate::mesher::sunset_greedy::merge(&mut mesh.solid);
        mesh.solid_tints.clear();
    }
}
