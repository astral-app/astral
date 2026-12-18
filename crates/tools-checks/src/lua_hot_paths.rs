use astral_tools_build::problems;

pub fn check(files: &[String]) -> Result<(), String> {
    problems::check_files("lua hot paths", files, |source| {
        astral_lint::hot_path::findings(source)
            .into_iter()
            .map(|finding| {
                (
                    finding.line,
                    format!(
                        "{} runs on every redraw inside {}; read it once outside, or cache it",
                        finding.call, finding.registrar
                    ),
                )
            })
            .collect()
    })
}

pub fn check_plugins() -> Result<(), String> {
    check(&astral_tools_build::repo::tracked_files(&[
        "packages/addons/plugins/*.lua",
        "packages/addons/internal/*.lua",
    ])?)
}
