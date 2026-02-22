pub struct ServerConfig {
    pub port: u16,
    pub seed: i32,
    pub view_distance: u32,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            port: 25565,
            seed: 123,
            view_distance: 8,
        }
    }
}
