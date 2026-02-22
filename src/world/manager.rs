use std::collections::HashMap;

use crate::world::chunk::Chunk;
use crate::world::generation;

pub struct WorldManager {
    seed: i32,
    chunks: HashMap<(i32, i32), Chunk>,
}

impl WorldManager {
    pub fn new(seed: i32) -> Self {
        Self {
            seed,
            chunks: HashMap::new(),
        }
    }

    pub fn get_or_generate_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| generation::generate_chunk(chunk_x, chunk_z, self.seed))
    }
}
