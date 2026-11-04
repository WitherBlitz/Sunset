// The leaf-culling module (mixins/sunset/leaves.rs) as Horizon's mesher gets it, tested on
// its own: `chunk::Chunk` stands in for Horizon's, with the methods the module calls.
#![allow(dead_code)]

mod mesher {
    #[path = "../../mixins/sunset/leaves.rs"]
    pub mod sunset_leaves;
}

mod chunk {
    pub struct Chunk;
    impl Chunk {
        pub fn min_y(&self) -> i32 {
            -64
        }
        pub fn section_index(&self, y: i32) -> Option<usize> {
            (-64..320).contains(&y).then(|| ((y + 64) >> 4) as usize)
        }
    }
}
