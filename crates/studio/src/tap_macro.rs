use serde::Deserialize;

const MAX_WAIT_MS: u64 = 60_000;

#[derive(Deserialize)]
pub struct RecordedTap {
    identifier: String,
    seconds_before: f64,
}

fn lua_string(text: &str) -> String {
    let mut quoted = String::from("\"");

    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            character if character.is_control() => {
                quoted.push_str(&format!("\\u{{{:x}}}", u32::from(character)));
            }
            character => quoted.push(character),
        }
    }

    quoted.push('"');
    quoted
}

fn wait_ms(seconds: f64) -> u64 {
    if seconds.is_finite() && seconds > 0.0 {
        ((seconds * 1000.0).round() as u64).min(MAX_WAIT_MS)
    } else {
        0
    }
}

pub fn skeleton(taps: &[RecordedTap]) -> String {
    let mut steps = String::new();

    for (index, tap) in taps.iter().enumerate() {
        let wait = if index == 0 {
            0
        } else {
            wait_ms(tap.seconds_before)
        };
        steps.push_str(&format!(
            "\t{{ id = {}, wait_ms = {wait} }},\n",
            lua_string(&tap.identifier)
        ));
    }

    format!(
        "local RECORDED_TAPS = {{\n{steps}}}\n\nlocal fn replay_taps(index)\n\tlocal step = RECORDED_TAPS[index]\n\tif step == nil then\n\t\treturn\n\tend\n\tastral.time.after(step.wait_ms, fn()\n\t\tif not astral.ui.press(step.id) then\n\t\t\tastral.log($\"could not press {{step.id}}\")\n\t\t\treturn\n\t\tend\n\t\treplay_taps(index + 1)\n\tend)\nend\n\nastral.commands.register({{\n\tname = \"replay\",\n\tdescription = \"Replays the recorded taps\",\n\texecute = fn()\n\t\treplay_taps(1)\n\tend,\n}})\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(identifier: &str, seconds_before: f64) -> RecordedTap {
        RecordedTap {
            identifier: identifier.to_owned(),
            seconds_before,
        }
    }

    #[test]
    fn lists_each_press_with_the_wait_before_it() {
        let lua = skeleton(&[
            tap("navigation.channel:1", 4.2),
            tap("message.content:\"2\"", 1.25),
        ]);
        assert!(lua.contains("{ id = \"navigation.channel:1\", wait_ms = 0 },"));
        assert!(lua.contains("{ id = \"message.content:\\\"2\\\"\", wait_ms = 1250 },"));
        assert!(lua.contains("astral.ui.press(step.id)"));
    }

    #[test]
    fn caps_long_pauses() {
        let lua = skeleton(&[tap("a", 0.0), tap("b", 600.0)]);
        assert!(lua.contains("wait_ms = 60000"));
    }
}
