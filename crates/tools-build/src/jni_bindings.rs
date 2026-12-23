use crate::repo;

const NATIVE_SOURCES: &str = "apps/android/native/src";
const EXPORT_PREFIX: &str = "pub extern \"system\" fn Java_app_astral_android_Native_";

#[derive(Debug)]
pub struct Export {
    pub name: String,
    pub parameters: Vec<String>,
    pub returns: String,
}

fn base_type(rust: &str) -> &str {
    let rust = rust.trim();
    let rust = rust.rsplit("::").next().unwrap_or(rust);
    rust.split('<').next().unwrap_or(rust).trim()
}

pub fn parameter_type(rust: &str) -> Result<&'static str, String> {
    Ok(match base_type(rust) {
        "JString" => "Ljava/lang/String;",
        "JObjectArray" => "[Ljava/lang/String;",
        "JByteArray" => "[B",
        "JDoubleArray" => "[D",
        "JClass" => "Ljava/lang/Class;",
        "JObject" => "Ljava/lang/Object;",
        "jint" => "I",
        "jlong" => "J",
        "jboolean" => "Z",
        "jdouble" => "D",
        "jfloat" => "F",
        other => return Err(format!("no dex type for the JNI parameter type {other}")),
    })
}

pub fn return_type(name: &str, rust: &str) -> Result<&'static str, String> {
    Ok(match base_type(rust) {
        "jstring" | "JString" => "Ljava/lang/String;",
        "jbyteArray" | "JByteArray" => "[B",
        "jdoubleArray" | "JDoubleArray" => "[D",
        "jobjectArray" | "JObjectArray" => "[Ljava/lang/String;",
        "jobject" | "JObject" => "Ljava/lang/Object;",
        "jint" => "I",
        "jlong" => "J",
        "jboolean" => "Z",
        "jdouble" => "D",
        "jfloat" => "F",
        other => return Err(format!("{name} returns {other}, which has no dex type")),
    })
}

fn closing_parenthesis(text: &str) -> Option<usize> {
    let mut depth = 0usize;

    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth = depth.checked_sub(1)?;

                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }

    None
}

fn split_parameters(list: &str) -> Vec<(String, String)> {
    list.split(',')
        .map(str::trim)
        .filter(|parameter| !parameter.is_empty())
        .filter_map(|parameter| parameter.split_once(':'))
        .map(|(pattern, rust)| {
            (
                pattern.trim().trim_start_matches("mut ").trim().to_owned(),
                rust.trim().to_owned(),
            )
        })
        .collect()
}

fn export_at(source: &str) -> Result<Export, String> {
    let name: String = source
        .chars()
        .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
        .collect();
    let open = source
        .find('(')
        .ok_or_else(|| format!("{name} has no parameter list"))?;
    let close = open
        + closing_parenthesis(&source[open..])
            .ok_or_else(|| format!("{name} has an unclosed parameter list"))?;
    let mut parameters = split_parameters(&source[open + 1..close])
        .into_iter()
        .peekable();

    if parameters
        .next_if(|(_, rust)| base_type(rust) == "EnvUnowned")
        .is_none()
    {
        return Err(format!("{name} does not take EnvUnowned first"));
    }

    parameters.next_if(|(_, rust)| base_type(rust) == "JClass");
    let descriptors = parameters
        .map(|(_, rust)| parameter_type(&rust).map(str::to_owned))
        .collect::<Result<Vec<_>, String>>()?;
    let tail = source[close + 1..].trim_start();

    let returns = match tail.strip_prefix("->") {
        Some(rest) => return_type(&name, rest.split('{').next().unwrap_or_default())?.to_owned(),
        None => "V".to_owned(),
    };

    Ok(Export {
        name,
        parameters: descriptors,
        returns,
    })
}

pub fn exports(source: &str) -> Result<Vec<Export>, String> {
    source
        .match_indices(EXPORT_PREFIX)
        .map(|(index, _)| export_at(&source[index + EXPORT_PREFIX.len()..]))
        .collect()
}

pub fn native_exports() -> Result<Vec<Export>, String> {
    let directory = repo::path(&[NATIVE_SOURCES]);
    let mut files: Vec<_> = std::fs::read_dir(&directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .collect();
    files.sort();
    let mut all = Vec::new();

    for file in files {
        let source = std::fs::read_to_string(&file)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        all.extend(exports(&source).map_err(|error| format!("{}: {error}", file.display()))?);
    }

    all.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(all)
}
