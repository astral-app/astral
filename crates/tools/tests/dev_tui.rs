use astral_tools::dev_tui::{Action, App, Mode, plugins_from, status_lines};
use ratatui::crossterm::event::{KeyCode, KeyModifiers};
use serde_json::json;

fn status() -> serde_json::Value {
    json!({
        "astral": "0.9.0",
        "discord": "312.0",
        "plugins": [
            { "id": "pronouns", "name": "Pronouns", "version": "1.2.0", "enabled": true },
            { "id": "translate", "version": "0.4.1", "enabled": false },
            { "name": "nameless" }
        ]
    })
}

fn press(app: &mut App, code: KeyCode) -> Action {
    app.key(code, KeyModifiers::NONE)
}

#[test]
fn reads_plugins_and_scalar_status_fields() {
    let plugins = plugins_from(&status());
    assert_eq!(plugins.len(), 2);
    assert_eq!(plugins[1].name, "translate");
    assert!(plugins[0].enabled && !plugins[1].enabled);
    assert_eq!(status_lines(&status()), ["astral: 0.9.0", "discord: 312.0"]);
}

#[test]
fn space_toggles_the_selected_plugin() {
    let mut app = App::default();
    app.apply_status(&status());
    press(&mut app, KeyCode::Down);
    assert_eq!(
        press(&mut app, KeyCode::Char(' ')),
        Action::Toggle {
            id: "translate".into(),
            enabled: true
        }
    );
    assert!(app.plugins[1].enabled);
}

#[test]
fn eval_sends_the_typed_code_to_the_selected_plugin() {
    let mut app = App::default();
    app.apply_status(&status());
    press(&mut app, KeyCode::Char('e'));
    assert_eq!(app.mode, Mode::Eval);
    "1+1".chars().for_each(|character| {
        press(&mut app, KeyCode::Char(character));
    });
    assert_eq!(
        press(&mut app, KeyCode::Enter),
        Action::Eval {
            plugin: "pronouns".into(),
            code: "1+1".into()
        }
    );
    assert!(app.input.is_empty());
    assert_eq!(press(&mut app, KeyCode::Char('q')), Action::Nothing);
    press(&mut app, KeyCode::Esc);
    assert_eq!(press(&mut app, KeyCode::Char('q')), Action::Quit);
}

#[test]
fn selection_follows_the_plugin_across_refreshes() {
    let mut app = App::default();
    app.apply_status(&status());
    press(&mut app, KeyCode::Down);
    let mut reordered = status();
    reordered["plugins"]
        .as_array_mut()
        .expect("plugins")
        .reverse();
    app.apply_status(&reordered);
    assert_eq!(app.plugins[app.selected].id, "translate");
}

#[test]
fn the_log_keeps_its_newest_lines() {
    let mut app = App::default();
    (0..2100).for_each(|line| app.push_log(line.to_string()));
    assert_eq!(app.logs.len(), 2000);
    assert_eq!(app.logs.front().map(String::as_str), Some("100"));
}
