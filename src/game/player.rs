pub struct Player {
    pub id: u32,
    pub username: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub health: f32,
    pub dead: bool,
    pub last_attack_time: f64,
}

impl Player {
    pub fn new(id: u32, username: String, spawn_x: f32, spawn_y: f32, spawn_z: f32) -> Self {
        Self {
            id,
            username,
            x: spawn_x,
            y: spawn_y,
            z: spawn_z,
            yaw: 0.0,
            pitch: 0.0,
            health: 20.0,
            dead: false,
            last_attack_time: 0.0,
        }
    }
}
