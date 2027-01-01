//! Only the stable keys of pre-H2 learning rows. No launchable catalog.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Game {
    pub id: &'static str,
    pub name: &'static str,
}
pub const TANK: Game = Game {
    id: "tank-v1",
    name: "铁甲前线",
};
pub const PONG: Game = Game {
    id: "pong-v1",
    name: "Pong",
};
pub const INK: Game = Game {
    id: "ink-v1",
    name: "墨白双生",
};
pub const FPS: Game = Game {
    id: "fps-v1",
    name: "前线交锋",
};
pub const POOL: Game = Game {
    id: "pool-v1",
    name: "台球",
};
pub const POOL3: Game = Game {
    id: "pool3-v1",
    name: "3D台球",
};
pub const PATH: Game = Game {
    id: "path-v1",
    name: "阡陌交通",
};
pub fn key(id: &str) -> Option<Game> {
    [TANK, FPS, PONG, INK, POOL, POOL3, PATH]
        .into_iter()
        .find(|k| k.id == id)
}
