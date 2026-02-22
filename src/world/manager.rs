use std::collections::HashMap;

use crate::world::chunk::{self, Chunk};
use crate::world::generation;

pub struct WorldManager {
    seed: i32,
    chunks: HashMap<(i32, i32), Chunk>,
}

impl WorldManager {
    pub fn seed(&self) -> i32 {
        self.seed
    }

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

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn insert_chunk(&mut self, chunk_x: i32, chunk_z: i32, chunk: Chunk) {
        self.chunks.entry((chunk_x, chunk_z)).or_insert(chunk);
    }

    pub fn set_block(&mut self, world_x: i32, world_y: i32, world_z: i32, block_id: u8) -> bool {
        if world_y < 0 || world_y >= chunk::HEIGHT as i32 {
            return false;
        }

        let chunk_x = world_x.div_euclid(chunk::SIZE as i32);
        let chunk_z = world_z.div_euclid(chunk::SIZE as i32);
        let local_x = world_x.rem_euclid(chunk::SIZE as i32) as usize;
        let local_y = world_y as usize;
        let local_z = world_z.rem_euclid(chunk::SIZE as i32) as usize;

        let Some(chunk) = self.chunks.get_mut(&(chunk_x, chunk_z)) else {
            return false;
        };
        chunk.set_block(local_x, local_y, local_z, block_id);
        true
    }
}
