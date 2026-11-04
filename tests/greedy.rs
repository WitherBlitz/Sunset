// The greedy-meshing module (mixins/sunset/greedy.rs) as Horizon's mesher gets it, tested
// on its own: `TerrainVertex` and `SectionMesh` stand in for the mesher's, with the fields
// the module reads.
#![allow(dead_code)]

mod mesher {
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct TerrainVertex {
        pub pos: [f32; 3],
        pub uv: [u16; 2],
        pub layer: u16,
        pub light: u16,
        pub color: u32,
    }

    pub struct SectionMesh {
        pub solid: Vec<TerrainVertex>,
        pub translucent: Vec<TerrainVertex>,
    }

    #[path = "../../mixins/sunset/greedy.rs"]
    pub mod sunset_greedy;
}
