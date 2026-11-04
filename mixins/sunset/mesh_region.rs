// A section starts meshing: record which neighbour cells hold real data, for leaf culling
// across section borders (leaves.rs).
fn sunset_mesh_region(region: &[[Option<&Chunk>; 3]; 3], sy: i32) {
    crate::mesher::sunset_leaves::note_region(region, sy);
}
