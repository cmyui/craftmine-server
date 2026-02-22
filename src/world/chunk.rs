pub const SIZE: usize = 24;
pub const HEIGHT: usize = 192;
pub const BLOCK_COUNT: usize = SIZE * HEIGHT * SIZE;

pub const BLOCK_AIR: u8 = 0;
pub const BLOCK_GRASS: u8 = 1;
pub const BLOCK_DIRT: u8 = 2;
pub const BLOCK_STONE: u8 = 3;
pub const BLOCK_BEDROCK: u8 = 4;
pub const BLOCK_WATER: u8 = 5;
pub const BLOCK_SAND: u8 = 6;

pub struct Chunk {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub block_ids: Box<[u8; BLOCK_COUNT]>,
}

impl Chunk {
    pub fn new(chunk_x: i32, chunk_z: i32) -> Self {
        Self {
            chunk_x,
            chunk_z,
            block_ids: Box::new([0u8; BLOCK_COUNT]),
        }
    }

    #[inline]
    pub fn index(x: usize, y: usize, z: usize) -> usize {
        x + SIZE * (y + HEIGHT * z)
    }

    #[inline]
    pub fn get_block(&self, x: i32, y: i32, z: i32) -> u8 {
        if x < 0 || x >= SIZE as i32 || y < 0 || y >= HEIGHT as i32 || z < 0 || z >= SIZE as i32 {
            return BLOCK_AIR;
        }
        self.block_ids[Self::index(x as usize, y as usize, z as usize)]
    }

    #[inline]
    pub fn set_block(&mut self, x: usize, y: usize, z: usize, id: u8) {
        self.block_ids[Self::index(x, y, z)] = id;
    }
}
