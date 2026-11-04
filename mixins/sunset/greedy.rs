// Sunset's greedy meshing, added to Horizon's mesher as `crate::mesher::sunset_greedy`.
//
// Before a section's solid quads are sorted by the side they face (a HEAD hook on
// `SectionMesh::sort_solid`), neighbouring block faces that would draw exactly the
// same pixels are merged into one larger quad: same plane, same facing, same sprite
// layer (and opaque flag), same UV orientation, and the same colour (tint, shade and
// ambient occlusion) and light at all four corners. The merged quad's UVs run from 0
// to its size in blocks; terrain.wgsl's `tile_uv` takes the sprite again per block,
// as separate faces would under its clamped sampler, and takes the mip level from the
// unwrapped UV. Everything else (partial faces, sloped or rotated quads, corners
// lit unevenly, fluids, translucent quads) stays as it was.
//
// A merged quad's UV counts blocks, past what the mesher's fixed point holds (32768 steps
// per unit, so under 2). With greedy mode on, sections store UVs at 2048 steps per unit
// (`SECTION_UV_STEPS`): `rescale` on every finished section mesh, and the OVERWRITE of
// `gfx::section_instance` for the step the shader decodes with. Model UVs (multiples of
// 1/32) stay exact, a UV can reach 32 (a merged quad spans at most a section, 16), and a
// rotated fluid UV moves by at most 1/4096 of its sprite.
//
// Greedy mode is chosen once, before any section is meshed (`choose_mode`), so every
// section of a run is meshed and drawn with the same step. Horizon's compact layout
// (`mesher::packed`) only takes the mesher's own UV steps, so in greedy mode it stands
// aside and those sections keep their vertices; with greedy mode off nothing here
// changes anything.

use super::TerrainVertex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Fixed-point UV steps per unit in section meshes in greedy mode (a power of two:
/// `instance_step`).
pub const SECTION_UV_STEPS: f32 = 2048.0;
/// The mesher's own steps (`mesher::UV_STEPS`).
const MESHER_UV_STEPS: f32 = 32768.0;
/// The raw UV of a sprite's far edge, in greedy mode.
const FULL: u16 = SECTION_UV_STEPS as u16;

/// Greedy mode: merging, the rescale and the step. Chosen once (`choose_mode`).
static MODE: AtomicBool = AtomicBool::new(false);
static CHOSEN: AtomicBool = AtomicBool::new(false);
/// Solid quads seen and written by the merge, for `/sunset`.
static QUADS_IN: AtomicU64 = AtomicU64::new(0);
static QUADS_OUT: AtomicU64 = AtomicU64::new(0);

/// Chooses greedy mode for the run, the first time it is called; later calls change
/// nothing. Whether greedy mode is on.
pub fn choose_mode(on: bool) -> bool {
    if !CHOSEN.swap(true, Ordering::SeqCst) {
        MODE.store(on, Ordering::SeqCst);
    }
    enabled()
}

pub fn enabled() -> bool {
    MODE.load(Ordering::Relaxed)
}

/// Solid quads that went into merged meshes, and those that came out.
pub fn totals() -> (u64, u64) {
    (QUADS_IN.load(Ordering::Relaxed), QUADS_OUT.load(Ordering::Relaxed))
}

/// What a mergeable quad shares with the quads it can merge with.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Key {
    /// The axis the quad lies across, and its plane's bits.
    axis: u8,
    plane: u32,
    /// Each corner's offset in the plane (bit 0: along the first in-plane axis, bit 1:
    /// the second) and its UV at the sprite's near or far edge (bit 2: u, bit 3: v), in
    /// corner order: the winding, the facing and the texture orientation at once.
    corners: u16,
    layer: u16,
    color: u32,
    light: u16,
}

/// A mergeable quad: its key and its cell in the plane.
#[derive(Clone, Copy, Debug)]
struct Cell {
    key: Key,
    s: u8,
    t: u8,
}

/// Whether `quad` covers one whole block cell of an axis plane with its whole sprite,
/// lit and coloured the same at every corner, and where.
fn cell(quad: &[TerrainVertex; 4]) -> Option<Cell> {
    let v0 = quad[0];
    if quad.iter().any(|v| v.color != v0.color || v.light != v0.light || v.layer != v0.layer) {
        return None;
    }
    let axis = (0..3).find(|&a| quad.iter().all(|v| v.pos[a] == v0.pos[a]))?;
    let (sa, ta) = ((axis + 1) % 3, (axis + 2) % 3);
    let s0 = quad.iter().map(|v| v.pos[sa]).fold(f32::INFINITY, f32::min);
    let t0 = quad.iter().map(|v| v.pos[ta]).fold(f32::INFINITY, f32::min);
    if s0.fract() != 0.0 || t0.fract() != 0.0 || !(0.0..16.0).contains(&s0) || !(0.0..16.0).contains(&t0) {
        return None;
    }
    let mut corners = 0u16;
    let mut seen = 0u8;
    for (i, v) in quad.iter().enumerate() {
        let unit = |d: f32| {
            if d == 0.0 {
                Some(0u8)
            } else if d == 1.0 {
                Some(1u8)
            } else {
                None
            }
        };
        let bits = unit(v.pos[sa] - s0)? | unit(v.pos[ta] - t0)? << 1;
        seen |= 1 << bits;
        let [u, w] = v.uv;
        let uv_bits = match (u, w) {
            (0, 0) => 0,
            (FULL, 0) => 4,
            (0, FULL) => 8,
            (FULL, FULL) => 12,
            _ => return None,
        };
        corners |= ((bits | uv_bits) as u16) << (i * 4);
    }
    if seen != 0b1111 {
        return None;
    }
    // The UVs must follow the plane: u along one in-plane axis, v along the other.
    let (u_axis, v_axis) = (uv_axis(corners, 2), uv_axis(corners, 3));
    if u_axis.is_none() || v_axis.is_none() || u_axis == v_axis {
        return None;
    }
    Some(Cell {
        key: Key {
            axis: axis as u8,
            plane: v0.pos[axis].to_bits(),
            corners,
            layer: v0.layer,
            color: v0.color,
            light: v0.light,
        },
        s: s0 as u8,
        t: t0 as u8,
    })
}

/// Which in-plane axis (0: s, 1: t) the UV component at `bit` (2: u, 3: v) follows
/// in a key's corners, if it follows one.
fn uv_axis(corners: u16, bit: u16) -> Option<u8> {
    let corner = |i: u16| (corners >> (i * 4)) & 0xF;
    let follows = |axis: u16| {
        let same = (0..4).all(|i| (corner(i) >> axis & 1) == (corner(i) >> bit & 1));
        let opposite = (0..4).all(|i| (corner(i) >> axis & 1) != (corner(i) >> bit & 1));
        same || opposite
    };
    match (follows(0), follows(1)) {
        (true, false) => Some(0),
        (false, true) => Some(1),
        _ => None,
    }
}

/// The merged quad of `key` over cells `s..s + w`, `t..t + h`.
fn quad(key: &Key, s: u8, t: u8, w: u8, h: u8) -> [TerrainVertex; 4] {
    let axis = key.axis as usize;
    let (sa, ta) = ((axis + 1) % 3, (axis + 2) % 3);
    let u_extent = if uv_axis(key.corners, 2) == Some(0) { w } else { h };
    let v_extent = if uv_axis(key.corners, 3) == Some(0) { w } else { h };
    std::array::from_fn(|i| {
        let c = (key.corners >> (i * 4)) & 0xF;
        let mut pos = [0.0f32; 3];
        pos[axis] = f32::from_bits(key.plane);
        pos[sa] = f32::from(s + if c & 1 != 0 { w } else { 0 });
        pos[ta] = f32::from(t + if c & 2 != 0 { h } else { 0 });
        let u = if c & 4 != 0 { u16::from(u_extent) * FULL } else { 0 };
        let v = if c & 8 != 0 { u16::from(v_extent) * FULL } else { 0 };
        TerrainVertex {
            pos,
            uv: [u, v],
            layer: key.layer,
            light: key.light,
            color: key.color,
        }
    })
}

/// Greedy rectangles over a 16x16 plane of occupied cells, rows first.
fn rectangles(occupied: &mut [u16; 16], mut emit: impl FnMut(u8, u8, u8, u8)) {
    for t in 0..16usize {
        while occupied[t] != 0 {
            let s = occupied[t].trailing_zeros() as usize;
            let run = (occupied[t] >> s).trailing_ones() as usize;
            let mask = (((1u32 << run) - 1) << s) as u16;
            let mut h = 1;
            while t + h < 16 && occupied[t + h] & mask == mask {
                h += 1;
            }
            for row in &mut occupied[t..t + h] {
                *row &= !mask;
            }
            emit(s as u8, t as u8, run as u8, h as u8);
        }
    }
}

thread_local! {
    // Each meshing worker's buffers, kept between sections.
    static SCRATCH: std::cell::RefCell<Scratch> = Default::default();
}

#[derive(Default)]
struct Scratch {
    groups: Vec<(Key, usize, [u16; 16])>,
    group_of: Vec<u32>,
    out: Vec<TerrainVertex>,
}

/// Merges `solid`'s quads in greedy mode, keeping the order of everything it doesn't merge;
/// a group of merged quads takes the place of its first quad, so a base still draws before
/// its overlay. Whether any quad merged.
pub fn merge(solid: &mut Vec<TerrainVertex>) -> bool {
    enabled() && merge_now(solid)
}

/// `merge` whether or not greedy mode is on.
pub fn merge_now(solid: &mut Vec<TerrainVertex>) -> bool {
    solid.len() >= 8 && SCRATCH.with_borrow_mut(|scratch| merge_with(solid, scratch))
}

fn merge_with(solid: &mut Vec<TerrainVertex>, scratch: &mut Scratch) -> bool {
    let quads = solid.as_chunks::<4>().0;
    scratch.groups.clear();
    scratch.group_of.clear();
    // Each mergeable quad's group; a quad landing on a cell its group already holds
    // (a duplicate face) is left as it is.
    for q in quads {
        let mut group = u32::MAX;
        if let Some(c) = cell(q) {
            let index = match scratch.groups.iter().position(|g| g.0 == c.key) {
                Some(i) => i,
                None => {
                    scratch.groups.push((c.key, scratch.group_of.len(), [0; 16]));
                    scratch.groups.len() - 1
                }
            };
            let rows = &mut scratch.groups[index].2;
            let bit = 1u16 << c.s;
            if rows[c.t as usize] & bit == 0 {
                rows[c.t as usize] |= bit;
                group = index as u32;
            }
        }
        scratch.group_of.push(group);
    }
    // Only groups of two or more quads change anything.
    let mut sizes = vec![0u32; scratch.groups.len()];
    for &g in &scratch.group_of {
        if g != u32::MAX {
            sizes[g as usize] += 1;
        }
    }
    if sizes.iter().all(|&n| n < 2) {
        return false;
    }
    let out = &mut scratch.out;
    out.clear();
    for (i, q) in quads.iter().enumerate() {
        let g = scratch.group_of[i];
        if g == u32::MAX || sizes[g as usize] < 2 {
            out.extend_from_slice(q);
            continue;
        }
        let (key, first, rows) = &mut scratch.groups[g as usize];
        if *first != i {
            continue;
        }
        let key = *key;
        rectangles(rows, |s, t, w, h| out.extend_from_slice(&quad(&key, s, t, w, h)));
    }
    let (before, after) = (quads.len(), out.len() / 4);
    QUADS_IN.fetch_add(before as u64, Ordering::Relaxed);
    QUADS_OUT.fetch_add(after as u64, Ordering::Relaxed);
    if after == before {
        // Groups that never touched: the same quads in the same order.
        return false;
    }
    solid.clear();
    solid.extend_from_slice(out);
    true
}

/// The mesher's raw UVs per raw UV in greedy mode.
const RESCALE: u32 = (MESHER_UV_STEPS / SECTION_UV_STEPS) as u32;

/// One UV component from the mesher's step to `SECTION_UV_STEPS`, rounded.
pub fn rescale_uv(raw: u16) -> u16 {
    ((u32::from(raw) + RESCALE / 2) / RESCALE) as u16
}

/// Every vertex of a finished section mesh at `SECTION_UV_STEPS`, in greedy mode.
pub fn rescale(mesh: &mut super::SectionMesh) {
    if !enabled() {
        return;
    }
    for v in mesh.solid.iter_mut().chain(mesh.translucent.iter_mut()) {
        v.uv = [rescale_uv(v.uv[0]), rescale_uv(v.uv[1])];
    }
}

/// `gfx::section_instance`: a section's camera-relative origin and its UV step (the
/// mesher's, or `SECTION_UV_STEPS` in greedy mode), the step's free mantissa holding the
/// fade-in, negated past its fade code while it fades in over far terrain.
pub fn section_instance(origin: [f32; 3], fade: u32, visibility: f32) -> [f32; 4] {
    let step = 1.0 / if enabled() { SECTION_UV_STEPS } else { MESHER_UV_STEPS };
    let w = if fade == 0 {
        let faded = ((1.0 - visibility) * 8_388_608.0).round().clamp(0.0, 8_388_607.0) as u32;
        f32::from_bits(step.to_bits() | faded)
    } else {
        -(fade as f32 + step)
    };
    [origin[0], origin[1], origin[2], w]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(pos: [f32; 3], uv: [u16; 2]) -> TerrainVertex {
        TerrainVertex { pos, uv, layer: 7, light: 0xF0, color: 0xFFFF_FFFF }
    }

    /// The top face of the block at (x, y, z), as block models wind it, full sprite.
    fn top(x: f32, y: f32, z: f32) -> [TerrainVertex; 4] {
        let b = y + 1.0;
        [
            v([x, b, z], [0, 0]),
            v([x, b, z + 1.0], [0, FULL]),
            v([x + 1.0, b, z + 1.0], [FULL, FULL]),
            v([x + 1.0, b, z], [FULL, 0]),
        ]
    }

    fn mesh(quads: &[[TerrainVertex; 4]]) -> Vec<TerrainVertex> {
        quads.iter().flatten().copied().collect()
    }

    /// The UV each sample point of the top plane at height `y` takes, as terrain.wgsl's
    /// `tile_uv` wraps it: four samples per block each way.
    fn sampled(solid: &[TerrainVertex], y: f32) -> Vec<((u32, u32), (f32, f32))> {
        let mut out = Vec::new();
        for q in solid.chunks(4) {
            if q[0].pos[1] != y {
                continue;
            }
            let (xs, zs) = (q.iter().map(|v| v.pos[0]), q.iter().map(|v| v.pos[2]));
            let (x0, x1) = (xs.clone().fold(f32::MAX, f32::min), xs.fold(f32::MIN, f32::max));
            let (z0, z1) = (zs.clone().fold(f32::MAX, f32::min), zs.fold(f32::MIN, f32::max));
            // Bilinear UV over the quad (axis-aligned: u follows x, v follows z here).
            let corner = |x: f32, z: f32| q.iter().find(|v| v.pos[0] == x && v.pos[2] == z).unwrap().uv;
            let (a, c) = (corner(x0, z0), corner(x1, z1));
            for xi in (x0 as u32 * 4)..(x1 as u32 * 4) {
                for zi in (z0 as u32 * 4)..(z1 as u32 * 4) {
                    let (px, pz) = ((xi as f32 + 0.5) / 4.0, (zi as f32 + 0.5) / 4.0);
                    let fu = (px - x0) / (x1 - x0);
                    let fv = (pz - z0) / (z1 - z0);
                    let u = (f32::from(a[0]) + (f32::from(c[0]) - f32::from(a[0])) * fu) / FULL as f32;
                    let w = (f32::from(a[1]) + (f32::from(c[1]) - f32::from(a[1])) * fv) / FULL as f32;
                    let wrap = |t: f32| t - (t.ceil() - 1.0).max(0.0);
                    out.push(((xi, zi), (wrap(u), wrap(w))));
                }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    #[test]
    fn a_flat_field_becomes_one_quad_that_samples_the_same() {
        let quads: Vec<_> = (0..16).flat_map(|x| (0..16).map(move |z| top(x as f32, 4.0, z as f32))).collect();
        let before = mesh(&quads);
        let mut after = before.clone();
        assert!(merge_now(&mut after));
        assert_eq!(after.len(), 4, "256 tops make one quad");
        let (a, b) = (sampled(&before, 5.0), sampled(&after, 5.0));
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.0, y.0);
            assert!((x.1.0 - y.1.0).abs() < 1e-5 && (x.1.1 - y.1.1).abs() < 1e-5, "{x:?} {y:?}");
        }
    }

    #[test]
    fn uneven_light_layers_and_partial_faces_stay() {
        let mut lit = top(1.0, 0.0, 0.0);
        lit[2].light = 0x80;
        let mut other_layer = top(2.0, 0.0, 0.0);
        for v in &mut other_layer {
            v.layer = 9;
        }
        let mut half = top(3.0, 0.0, 0.0);
        half[2].uv = [FULL / 2, FULL];
        let quads = [top(0.0, 0.0, 0.0), lit, other_layer, half, top(4.0, 0.0, 0.0)];
        let before = mesh(&quads);
        let mut after = before.clone();
        // Only the two plain tops at x = 0 and 4 match, and they don't touch: nothing merges.
        assert!(!merge_now(&mut after));
        assert_eq!(after.len(), before.len());
    }

    #[test]
    fn a_group_takes_the_place_of_its_first_quad() {
        let layered = |x: f32| {
            let mut q = top(x, 0.0, 0.0);
            for v in &mut q {
                v.layer = 9;
            }
            q
        };
        // base, overlay, base, overlay: the bases' merged quad comes first.
        let mut solid = mesh(&[top(0.0, 0.0, 0.0), layered(0.0), top(1.0, 0.0, 0.0), layered(1.0)]);
        assert!(merge_now(&mut solid));
        assert_eq!(solid.len(), 8);
        assert_eq!(solid[0].layer, 7);
        assert_eq!(solid[4].layer, 9);
    }

    #[test]
    fn rectangles_cover_every_cell_once() {
        let mut rows = [0u16; 16];
        rows[0] = 0b0111;
        rows[1] = 0b0111;
        rows[2] = 0b0001;
        rows[5] = 0xFFFF;
        let original = rows;
        let mut covered = [0u16; 16];
        rectangles(&mut rows, |s, t, w, h| {
            for row in &mut covered[t as usize..(t + h) as usize] {
                let mask = (((1u32 << w) - 1) << s) as u16;
                assert_eq!(*row & mask, 0, "covered twice");
                *row |= mask;
            }
        });
        assert_eq!(covered, original);
        assert_eq!(rows, [0; 16]);
    }

    #[test]
    fn the_mode_is_chosen_once_and_sets_rescale_and_step_together() {
        // Off until chosen: the mesher's own step, no rescale.
        assert_eq!(section_instance([0.0; 3], 0, 1.0)[3], 1.0 / MESHER_UV_STEPS);
        let mut mesh = super::super::SectionMesh {
            solid: vec![TerrainVertex { pos: [0.0; 3], uv: [32768, 16384], layer: 0, light: 0, color: 0 }],
            translucent: vec![TerrainVertex { pos: [0.0; 3], uv: [8192, 0], layer: 0, light: 0, color: 0 }],
        };
        assert!(choose_mode(true));
        assert!(choose_mode(false), "chosen once");
        rescale(&mut mesh);
        assert_eq!(mesh.solid[0].uv, [FULL, FULL / 2]);
        assert_eq!(mesh.translucent[0].uv, [FULL / 4, 0]);
        let w = section_instance([0.0; 3], 0, 1.0)[3];
        assert_eq!(w, 1.0 / SECTION_UV_STEPS);
        let faded = section_instance([0.0; 3], 0, 0.5)[3];
        assert_eq!(f32::from_bits(faded.to_bits() & 0xff80_0000), 1.0 / SECTION_UV_STEPS);
        assert_eq!(section_instance([0.0; 3], 7, 0.5)[3], -(7.0 + 1.0 / SECTION_UV_STEPS));
        // Model UVs stay exact.
        for i in 0..64u32 {
            let u = i as f32 / 32.0;
            let mesher = (u * MESHER_UV_STEPS) as u16;
            assert_eq!(f32::from(rescale_uv(mesher)) / SECTION_UV_STEPS, u);
        }
    }
}
