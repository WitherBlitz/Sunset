// A section mesh is finished: in greedy mode its UVs go to the step `section_instance` then
// decodes with, so a merged face's UV can count blocks (greedy.rs).
fn sunset_mesh_done(mesh: SectionMesh) -> SectionMesh {
    let mut mesh = mesh;
    crate::mesher::sunset_greedy::rescale(&mut mesh);
    mesh
}
