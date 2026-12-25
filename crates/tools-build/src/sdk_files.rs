pub const PERMISSIONS: &str = include_str!("../../../packages/sdk/permissions.toml");
pub const RES_IMAGES: &str = include_str!("../../../packages/sdk/res-images.txt");
pub const NODE_PERMISSIONS: &str = include_str!("../../../packages/sdk/node-permissions.toml");

pub const FILES: [(&str, &str); 7] = [
    ("permissions.toml", PERMISSIONS),
    ("node-permissions.toml", NODE_PERMISSIONS),
    ("res-images.txt", RES_IMAGES),
    (
        "library/astral.lua",
        include_str!("../../../packages/sdk/library/astral.lua"),
    ),
    (
        "library/discord.lua",
        include_str!("../../../packages/sdk/library/discord.lua"),
    ),
    (
        "library/pluto.lua",
        include_str!("../../../packages/sdk/library/pluto.lua"),
    ),
    (
        "library/regex.lua",
        include_str!("../../../packages/sdk/library/regex.lua"),
    ),
];
