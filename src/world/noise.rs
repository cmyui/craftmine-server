// Port of FastNoise v0.4.1 by Jordan Peck (MIT License)
// Only the subset needed for this project: Perlin + PerlinFractal (FBM), Quintic interpolation

const GRAD_X: [f32; 12] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0];
const GRAD_Y: [f32; 12] = [1.0, 1.0, -1.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -1.0, 1.0, -1.0];
const GRAD_Z: [f32; 12] = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0];

fn fast_floor(f: f32) -> i32 {
    if f >= 0.0 { f as i32 } else { f as i32 - 1 }
}

fn interp_quintic(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + t * (b - a)
}

pub struct FastNoise {
    perm: [u8; 512],
    perm12: [u8; 512],
    seed: i32,
    frequency: f32,
    octaves: i32,
    lacunarity: f32,
    gain: f32,
    fractal_bounding: f32,
}

impl FastNoise {
    pub fn new() -> Self {
        let mut noise = Self {
            perm: [0; 512],
            perm12: [0; 512],
            seed: 1337,
            frequency: 0.01,
            octaves: 3,
            lacunarity: 2.0,
            gain: 0.5,
            fractal_bounding: 0.0,
        };
        noise.set_seed(1337);
        noise.calculate_fractal_bounding();
        noise
    }

    pub fn set_seed(&mut self, seed: i32) {
        self.seed = seed;

        // Matching C++ std::mt19937_64 seeded with the given seed
        let mut rng = Mt19937_64::new(seed as u64);

        for i in 0..256u16 {
            self.perm[i as usize] = i as u8;
        }

        for j in 0..256usize {
            let r = (rng.next() % (256 - j) as u64) as usize;
            let k = r + j;
            let l = self.perm[j];
            self.perm[j] = self.perm[k];
            self.perm[j + 256] = self.perm[j];
            self.perm[k] = l;
            self.perm12[j] = self.perm[j] % 12;
            self.perm12[j + 256] = self.perm[j] % 12;
        }
    }

    pub fn set_frequency(&mut self, frequency: f32) {
        self.frequency = frequency;
    }

    pub fn set_fractal_octaves(&mut self, octaves: i32) {
        self.octaves = octaves;
        self.calculate_fractal_bounding();
    }

    fn calculate_fractal_bounding(&mut self) {
        let mut amp = self.gain;
        let mut amp_fractal: f32 = 1.0;
        for _ in 1..self.octaves {
            amp_fractal += amp;
            amp *= self.gain;
        }
        self.fractal_bounding = 1.0 / amp_fractal;
    }

    fn index2d_12(&self, offset: u8, x: i32, y: i32) -> u8 {
        self.perm12[((x & 0xff) as u8).wrapping_add(self.perm[((y & 0xff) as u8).wrapping_add(offset) as usize]) as usize]
    }

    fn index3d_12(&self, offset: u8, x: i32, y: i32, z: i32) -> u8 {
        self.perm12[((x & 0xff) as u8).wrapping_add(
            self.perm[((y & 0xff) as u8).wrapping_add(
                self.perm[((z & 0xff) as u8).wrapping_add(offset) as usize]
            ) as usize]
        ) as usize]
    }

    fn grad_coord_2d(&self, offset: u8, x: i32, y: i32, xd: f32, yd: f32) -> f32 {
        let lut_pos = self.index2d_12(offset, x, y) as usize;
        xd * GRAD_X[lut_pos] + yd * GRAD_Y[lut_pos]
    }

    fn grad_coord_3d(&self, offset: u8, x: i32, y: i32, z: i32, xd: f32, yd: f32, zd: f32) -> f32 {
        let lut_pos = self.index3d_12(offset, x, y, z) as usize;
        xd * GRAD_X[lut_pos] + yd * GRAD_Y[lut_pos] + zd * GRAD_Z[lut_pos]
    }

    fn single_perlin_2d(&self, offset: u8, x: f32, y: f32) -> f32 {
        let x0 = fast_floor(x);
        let y0 = fast_floor(y);
        let x1 = x0 + 1;
        let y1 = y0 + 1;

        // Quintic interpolation (default)
        let xs = interp_quintic(x - x0 as f32);
        let ys = interp_quintic(y - y0 as f32);

        let xd0 = x - x0 as f32;
        let yd0 = y - y0 as f32;
        let xd1 = xd0 - 1.0;
        let yd1 = yd0 - 1.0;

        let xf0 = lerp(
            self.grad_coord_2d(offset, x0, y0, xd0, yd0),
            self.grad_coord_2d(offset, x1, y0, xd1, yd0),
            xs,
        );
        let xf1 = lerp(
            self.grad_coord_2d(offset, x0, y1, xd0, yd1),
            self.grad_coord_2d(offset, x1, y1, xd1, yd1),
            xs,
        );

        lerp(xf0, xf1, ys)
    }

    fn single_perlin_3d(&self, offset: u8, x: f32, y: f32, z: f32) -> f32 {
        let x0 = fast_floor(x);
        let y0 = fast_floor(y);
        let z0 = fast_floor(z);
        let x1 = x0 + 1;
        let y1 = y0 + 1;
        let z1 = z0 + 1;

        // Quintic interpolation (default)
        let xs = interp_quintic(x - x0 as f32);
        let ys = interp_quintic(y - y0 as f32);
        let zs = interp_quintic(z - z0 as f32);

        let xd0 = x - x0 as f32;
        let yd0 = y - y0 as f32;
        let zd0 = z - z0 as f32;
        let xd1 = xd0 - 1.0;
        let yd1 = yd0 - 1.0;
        let zd1 = zd0 - 1.0;

        let xf00 = lerp(
            self.grad_coord_3d(offset, x0, y0, z0, xd0, yd0, zd0),
            self.grad_coord_3d(offset, x1, y0, z0, xd1, yd0, zd0),
            xs,
        );
        let xf10 = lerp(
            self.grad_coord_3d(offset, x0, y1, z0, xd0, yd1, zd0),
            self.grad_coord_3d(offset, x1, y1, z0, xd1, yd1, zd0),
            xs,
        );
        let xf01 = lerp(
            self.grad_coord_3d(offset, x0, y0, z1, xd0, yd0, zd1),
            self.grad_coord_3d(offset, x1, y0, z1, xd1, yd0, zd1),
            xs,
        );
        let xf11 = lerp(
            self.grad_coord_3d(offset, x0, y1, z1, xd0, yd1, zd1),
            self.grad_coord_3d(offset, x1, y1, z1, xd1, yd1, zd1),
            xs,
        );

        let yf0 = lerp(xf00, xf10, ys);
        let yf1 = lerp(xf01, xf11, ys);

        lerp(yf0, yf1, zs)
    }

    /// 2D PerlinFractal FBM - used for heightmap generation
    pub fn get_noise_2d(&self, x: f32, y: f32) -> f32 {
        let mut x = x * self.frequency;
        let mut y = y * self.frequency;

        let mut sum = self.single_perlin_2d(self.perm[0], x, y);
        let mut amp: f32 = 1.0;
        let mut i = 0;

        loop {
            i += 1;
            if i >= self.octaves {
                break;
            }
            x *= self.lacunarity;
            y *= self.lacunarity;
            amp *= self.gain;
            sum += self.single_perlin_2d(self.perm[i as usize], x, y) * amp;
        }

        sum * self.fractal_bounding
    }

    /// 3D PerlinFractal FBM - used for cave generation
    /// Note: cave noise uses PerlinFractal type but does NOT set FractalType or octaves,
    /// so it uses defaults (FBM, 3 octaves). However, GetNoise with PerlinFractal
    /// dispatches to SinglePerlinFractalFBM which uses the configured octaves.
    /// The cave noise only sets NoiseType, Seed, Frequency -- octaves defaults to 3.
    pub fn get_noise_3d(&self, x: f32, y: f32, z: f32) -> f32 {
        let mut x = x * self.frequency;
        let mut y = y * self.frequency;
        let mut z = z * self.frequency;

        let mut sum = self.single_perlin_3d(self.perm[0], x, y, z);
        let mut amp: f32 = 1.0;
        let mut i = 0;

        loop {
            i += 1;
            if i >= self.octaves {
                break;
            }
            x *= self.lacunarity;
            y *= self.lacunarity;
            z *= self.lacunarity;
            amp *= self.gain;
            sum += self.single_perlin_3d(self.perm[i as usize], x, y, z) * amp;
        }

        sum * self.fractal_bounding
    }
}

// Minimal MT19937-64 implementation matching C++ std::mt19937_64
struct Mt19937_64 {
    mt: [u64; 312],
    mti: usize,
}

impl Mt19937_64 {
    fn new(seed: u64) -> Self {
        let mut state = Self {
            mt: [0u64; 312],
            mti: 312,
        };
        state.mt[0] = seed;
        for i in 1..312 {
            state.mt[i] = 6364136223846793005u64
                .wrapping_mul(state.mt[i - 1] ^ (state.mt[i - 1] >> 62))
                .wrapping_add(i as u64);
        }
        state.mti = 312;
        state
    }

    fn next(&mut self) -> u64 {
        const NN: usize = 312;
        const MM: usize = 156;
        const MATRIX_A: u64 = 0xB5026F5AA96619E9;
        const UM: u64 = 0xFFFFFFFF80000000; // upper 33 bits
        const LM: u64 = 0x7FFFFFFF; // lower 31 bits

        if self.mti >= NN {
            for i in 0..NN - 1 {
                let x = (self.mt[i] & UM) | (self.mt[i + 1] & LM);
                let src = if i < NN - MM { self.mt[i + MM] } else { self.mt[i + MM - NN] };
                self.mt[i] = src ^ (x >> 1) ^ (if x & 1 != 0 { MATRIX_A } else { 0 });
            }
            let x = (self.mt[NN - 1] & UM) | (self.mt[0] & LM);
            self.mt[NN - 1] = self.mt[MM - 1] ^ (x >> 1) ^ (if x & 1 != 0 { MATRIX_A } else { 0 });
            self.mti = 0;
        }

        let mut x = self.mt[self.mti];
        self.mti += 1;

        x ^= (x >> 29) & 0x5555555555555555;
        x ^= (x << 17) & 0x71D67FFFEDA60000;
        x ^= (x << 37) & 0xFFF7EEE000000000;
        x ^= x >> 43;

        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heightmap_noise_sample() {
        let mut noise = FastNoise::new();
        noise.set_seed(123);
        noise.set_frequency(0.00835);
        noise.set_fractal_octaves(16);

        // Test at world origin (chunk 0,0, block 0,0)
        let val = noise.get_noise_2d(0.0, 0.0);
        // Should produce a deterministic value
        println!("Noise at (0,0): {val}");
        assert!(val.is_finite());
    }

    #[test]
    fn test_cave_noise_sample() {
        let mut noise = FastNoise::new();
        noise.set_seed(123);
        noise.set_frequency(0.045);
        // octaves stays at default 3 (matching C++ which doesn't call SetFractalOctaves for cave noise)

        let val = noise.get_noise_3d(0.0, 0.0, 0.0);
        println!("Cave noise at (0,0,0): {val}");
        assert!(val.is_finite());
    }
}
