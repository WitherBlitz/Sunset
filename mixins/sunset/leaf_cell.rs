// Hollow leaf culling's "a cell this mesh may cull against": the section, and with Sunset's
// leaf culling the real neighbour cells just outside it (leaves.rs).
fn sunset_leaf_cell(x: i32, y: i32, z: i32) -> bool {
    crate::mesher::sunset_leaves::leaf_cell(x, y, z)
}
