pub const PERMISSIONS: &str = include_str!("../../sdk/permissions.toml");
pub const RES_IMAGES: &str = include_str!("../../sdk/res-images.txt");

pub const FILES: [(&str, &str); 5] = [
    ("permissions.toml", PERMISSIONS),
    ("res-images.txt", RES_IMAGES),
    (
        "library/astral.lua",
        include_str!("../../sdk/library/astral.lua"),
    ),
    (
        "library/discord.lua",
        include_str!("../../sdk/library/discord.lua"),
    ),
    (
        "library/regex.lua",
        include_str!("../../sdk/library/regex.lua"),
    ),
];
