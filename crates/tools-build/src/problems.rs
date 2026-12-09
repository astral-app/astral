use crate::repo;

pub fn report(label: &str, problems: &[String]) -> Result<(), String> {
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!("{label}:\n{}", problems.join("\n")))
    }
}

pub fn check_files<'a>(
    label: &str,
    files: impl IntoIterator<Item = &'a String>,
    findings: impl Fn(&str) -> Vec<(usize, String)>,
) -> Result<(), String> {
    let mut problems = Vec::new();

    for file in files {
        let source = repo::read(&repo::path(&[file]))?;
        problems.extend(
            findings(&source)
                .into_iter()
                .map(|(line, message)| format!("{file}:{line}: {message}")),
        );
    }

    report(label, &problems)
}

pub fn rewrite_files(files: &[String], fix: impl Fn(&str) -> String) -> Result<(), String> {
    for file in files {
        let path = repo::path(&[file]);
        let source = repo::read(&path)?;
        let fixed = fix(&source);

        if fixed != source {
            std::fs::write(&path, fixed).map_err(|error| format!("{file}: {error}"))?;
        }
    }

    Ok(())
}
