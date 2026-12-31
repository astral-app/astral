use serde::Deserialize;

#[derive(Deserialize)]
struct Listed {
    shaders: Vec<Shader>,
}

#[derive(Deserialize)]
struct Shader {
    name: String,
    line: Option<usize>,
    source: String,
}

#[test]
fn a_shader_no_phone_can_draw_is_refused_on_its_own_line() {
    let listed: Listed = toml::from_str(include_str!("data/shaders.toml")).unwrap();

    for shader in listed.shaders {
        let problem = astral_shader::problem(&shader.source);

        match shader.line {
            None => assert_eq!(problem, None, "{}", shader.name),
            Some(0) => assert!(
                problem.is_some_and(|text| !text.starts_with("line ")),
                "{}",
                shader.name
            ),
            Some(line) => assert!(
                problem
                    .as_ref()
                    .is_some_and(|text| text.starts_with(&format!("line {line}: "))),
                "{}: {problem:?}",
                shader.name
            ),
        }
    }
}
