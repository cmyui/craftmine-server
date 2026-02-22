use crate::world::chunk::{
    self, Chunk, BLOCK_AIR, BLOCK_BEDROCK, BLOCK_DIRT, BLOCK_GRASS, BLOCK_SAND, BLOCK_STONE,
    BLOCK_WATER,
};
use crate::world::noise::FastNoise;

const SEA_LEVEL: i32 = (chunk::HEIGHT / 2) as i32;

pub fn generate_chunk(chunk_x: i32, chunk_z: i32, seed: i32) -> Chunk {
    let mut chunk = Chunk::new(chunk_x, chunk_z);

    let mut heightmap = [0.0f32; chunk::SIZE * chunk::SIZE];
    gen_heightmap(&mut heightmap, chunk_x, chunk_z, seed);

    let mut noise_3d = FastNoise::new();
    noise_3d.set_seed(seed);
    noise_3d.set_frequency(0.045);
    // octaves stays at default 3, matching C++ (no SetFractalOctaves call for cave noise)

    for y in (0..chunk::HEIGHT).rev() {
        for z in 0..chunk::SIZE {
            for x in 0..chunk::SIZE {
                let world_x = x as f32 + (chunk::SIZE as f32 * chunk_x as f32);
                let world_z = z as f32 + (chunk::SIZE as f32 * chunk_z as f32);
                let world_y = y as f32;
                let noise_value = noise_3d.get_noise_3d(world_x, world_y, world_z);

                let column_height =
                    heightmap[x + chunk::SIZE * z] as i32 + (SEA_LEVEL - 30);
                let y_i32 = y as i32;

                // Only set blocks where current block is air (matching C++ check)
                if chunk.get_block(x as i32, y_i32, z as i32) != BLOCK_AIR {
                    continue;
                }

                let id;

                if y_i32 >= column_height && y_i32 + 2 < SEA_LEVEL {
                    id = BLOCK_WATER;
                } else if noise_value > 0.3 && y_i32 > 0 {
                    // Cave carving with water fill check
                    if (y as usize) < chunk::HEIGHT - 1
                        && (chunk.get_block(x as i32, y_i32 + 1, z as i32) == BLOCK_WATER
                            || chunk.get_block(x as i32, y_i32, z as i32) == BLOCK_WATER
                            || chunk.get_block(x as i32 - 1, y_i32, z as i32) == BLOCK_WATER
                            || chunk.get_block(x as i32 + 1, y_i32, z as i32) == BLOCK_WATER
                            || chunk.get_block(x as i32, y_i32, z as i32 - 1) == BLOCK_WATER
                            || chunk.get_block(x as i32, y_i32, z as i32 + 1) == BLOCK_WATER)
                    {
                        id = BLOCK_WATER;
                    } else {
                        id = BLOCK_AIR;
                    }
                } else if y_i32 <= column_height - 1
                    && y_i32 >= column_height - 3
                    && y_i32 < SEA_LEVEL - 2
                {
                    id = BLOCK_SAND;
                } else if y_i32 == column_height - 1 {
                    // Grass layer (skip tree/flower generation for Phase 1)
                    id = BLOCK_GRASS;
                } else if y_i32 > column_height - 4 && y_i32 < column_height {
                    // Dirt layer: if block above is air, make it grass; otherwise dirt
                    if (y as usize) < chunk::HEIGHT - 1
                        && chunk.get_block(x as i32, y_i32 + 1, z as i32) == BLOCK_AIR
                    {
                        id = BLOCK_GRASS;
                    } else {
                        id = BLOCK_DIRT;
                    }
                } else if y_i32 <= column_height - 4 && y_i32 > 0 {
                    id = BLOCK_STONE;
                } else if y_i32 == 0 {
                    id = BLOCK_BEDROCK;
                } else {
                    id = BLOCK_AIR;
                }

                chunk.set_block(x, y, z, id);
            }
        }
    }

    chunk
}

pub fn get_surface_height(world_x: f32, world_z: f32, seed: i32) -> i32 {
    let mut noise = FastNoise::new();
    noise.set_seed(seed);
    noise.set_frequency(0.00835);
    noise.set_fractal_octaves(16);

    let noise_value = noise.get_noise_2d(world_x, world_z);
    let terrain_height = (noise_value + 1.0) * 50.0 * 0.65;
    terrain_height as i32 + (SEA_LEVEL - 30)
}

fn gen_heightmap(heightmap: &mut [f32], chunk_x: i32, chunk_z: i32, seed: i32) {
    let mut noise = FastNoise::new();
    noise.set_seed(seed);
    noise.set_frequency(0.00835);
    noise.set_fractal_octaves(16);

    for x in 0..chunk::SIZE {
        for z in 0..chunk::SIZE {
            let world_x = x as f32 + (chunk::SIZE as f32 * chunk_x as f32);
            let world_z = z as f32 + (chunk::SIZE as f32 * chunk_z as f32);

            let noise_value = noise.get_noise_2d(world_x, world_z);
            let terrain_height = (noise_value + 1.0) * 50.0 * 0.65;

            heightmap[x + chunk::SIZE * z] = terrain_height;
        }
    }
}
