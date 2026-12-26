use astral_world::World;
use serde_json::Value;

const ME: &str = "1300000000020000100";
const CHAT: &str = "1580000000000001002";
const NOW: i64 = 1_797_310_000_000;
const OUTSIDE_THE_WORLD: [&str; 2] = ["SearchGifs", "TrendingGifs"];

fn filled(template: &str) -> String {
    template
        .replace("{channel_id}", CHAT)
        .replace("{guild_id}", astral_mirror::SERVER_ID)
        .replace("{user_id}", ME)
        .replace("{message_id}", "1")
}

#[test]
fn every_named_route_is_one_discord_has() {
    let (_, routes) = astral_base::enums::ALL
        .iter()
        .find(|(name, _)| *name == "Route")
        .expect("the routes");
    let mut world = World::lounge(ME, None, NOW);

    for (name, route) in *routes {
        if OUTSIDE_THE_WORLD.contains(name) {
            continue;
        }
        let (method, path) = route.split_once(' ').expect("a method and a path");
        world.request(method, &format!("/api/v9{}", filled(path)), &Value::Null);
    }

    assert_eq!(world.unsimulated, Vec::<String>::new());
}
