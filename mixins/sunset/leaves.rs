// Sunset's hollow leaf culling across section borders, added to Horizon's mesher as
// `crate::mesher::sunset_leaves`.
//
// Horizon's `Hollow` leaf culling drops a leaf's face toward another leaf only inside the
// section being meshed (`leaf_culling::in_section`). Across a border the mesher's padded
// snapshot copies the centre's edge into a missing chunk, so a neighbour cell there may not
// be real. The HEAD hook on `Mesher::mesh_reusing` records, for the meshing thread, which
// of the 3x3 chunk columns are present and which of the three section heights (below, this,
// above) they hold: the same test as `leaf_culling::known`. `in_section`'s OVERWRITE then
// also accepts the ring of cells just outside the section when that data is real.
//
// A face dropped toward a neighbour that isn't drawn (a chunk just outside the render
// distance) points away from the camera, which is inside the drawn region, so it can't be
// seen. The neighbour's own mesh drops its matching face, and a block edit or a chunk
// arriving remeshes the sections around it.

use std::sync::atomic::{AtomicBool, Ordering};

static ACROSS: AtomicBool = AtomicBool::new(false);

thread_local! {
    // Per meshing thread: [column z][column x][height: below, this, above].
    static KNOWN: std::cell::Cell<[[[bool; 3]; 3]; 3]> = const { std::cell::Cell::new([[[false; 3]; 3]; 3]) };
}

/// Lets `Hollow` leaf culling reach across section borders; whether that changed it.
pub fn set_across(on: bool) -> bool {
    ACROSS.swap(on, Ordering::Relaxed) != on
}

/// Records which neighbour cells of section `sy` of `region`'s centre hold real data.
pub fn note_region(region: &[[Option<&crate::chunk::Chunk>; 3]; 3], sy: i32) {
    let Some(center) = region[1][1] else {
        KNOWN.with(|k| k.set([[[false; 3]; 3]; 3]));
        return;
    };
    let base_y = center.min_y() + sy * 16;
    let mut known = [[[false; 3]; 3]; 3];
    for (cz, row) in region.iter().enumerate() {
        for (cx, chunk) in row.iter().enumerate() {
            if let Some(chunk) = chunk {
                for (h, y) in [base_y - 1, base_y, base_y + 16].into_iter().enumerate() {
                    known[cz][cx][h] = chunk.section_index(y).is_some();
                }
            }
        }
    }
    KNOWN.with(|k| k.set(known));
}

/// `leaf_culling::in_section`: the section's own cells, and, with leaves across
/// borders on, the ring just outside it where the neighbour's data is real.
pub fn leaf_cell(x: i32, y: i32, z: i32) -> bool {
    let inside = |v: i32| (0..16).contains(&v);
    if inside(x) && inside(y) && inside(z) {
        return true;
    }
    if !ACROSS.load(Ordering::Relaxed) {
        return false;
    }
    let ring = |v: i32| (-1..=16).contains(&v);
    if !ring(x) || !ring(y) || !ring(z) {
        return false;
    }
    let column = |v: i32| ((v + 16) >> 4) as usize;
    let height = match y {
        -1 => 0,
        16 => 2,
        _ => 1,
    };
    KNOWN.with(|k| k.get()[column(z)][column(x)][height])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaf_cells_cross_borders_only_onto_real_data() {
        set_across(false);
        assert!(leaf_cell(0, 0, 0) && leaf_cell(15, 15, 15));
        assert!(!leaf_cell(16, 3, 3));
        set_across(true);
        // Nothing recorded: no neighbour is known.
        KNOWN.with(|k| k.set([[[false; 3]; 3]; 3]));
        assert!(!leaf_cell(16, 3, 3) && !leaf_cell(3, -1, 3));
        let mut known = [[[false; 3]; 3]; 3];
        known[1][2][1] = true; // the +X column, this height
        known[1][1][2] = true; // this column, the section above
        KNOWN.with(|k| k.set(known));
        assert!(leaf_cell(16, 3, 3));
        assert!(leaf_cell(3, 16, 3));
        assert!(!leaf_cell(-1, 3, 3), "-X column missing");
        assert!(!leaf_cell(3, -1, 3), "the section below missing");
        assert!(!leaf_cell(17, 3, 3), "outside the ring");
        set_across(false);

        // A recorded region: the lowest section of a -64..320 column, with its +X neighbour.
        let chunk = crate::chunk::Chunk;
        let mut region: [[Option<&crate::chunk::Chunk>; 3]; 3] = [[None; 3]; 3];
        region[1][1] = Some(&chunk);
        region[1][2] = Some(&chunk);
        // The lowest section of a -64..320 column: nothing below it.
        note_region(&region, 0);
        set_across(true);
        assert!(leaf_cell(16, 0, 0), "+X column present");
        assert!(!leaf_cell(-1, 0, 0), "-X column missing");
        assert!(!leaf_cell(0, -1, 0), "below the world");
        assert!(leaf_cell(0, 16, 0), "the section above");
        set_across(false);
    }
}
