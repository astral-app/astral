use astral_lint::missing_values::findings;

const LOOKS: [&str; 2] = ["discord.message", "discord.user"];

fn marked(source: &str) -> Vec<String> {
    findings(source, &|path| LOOKS.contains(&path))
        .into_iter()
        .map(|finding| {
            let line = source[..finding.start].matches('\n').count() + 1;

            format!("{line}:{}", &source[finding.start..finding.end])
        })
        .collect()
}

#[test]
fn a_missing_message_is_followed_into_the_function_that_reads_it() {
    let source = "local fn measure(data)
	if data.nonce == nil or data.author.bot then
		return nil
	end
	return data.id
end

local fn outer(value)
	return measure(value)
end

local fn record_for(node)
	local record = latencies:get(node.message_id)
	if record then
		return record
	end
	local message = astral.discord.message(node.channel_id, node.message_id)
	record = measure(message)
	outer(astral.discord.message(\"1\", \"2\"))
	return record
end
";

    assert_eq!(marked(source), ["18:message", "19:outer"]);
}

#[test]
fn values_that_are_looked_at_first_are_left_alone() {
    for source in [
        "local m = astral.discord.message(1, 2)\nif m == nil then return end\nprint(m.id)",
        "local m = astral.discord.message(1, 2)\nif not m then return end\nprint(m.id)",
        "local m = astral.discord.message(1, 2)\nprint(m?.id)",
        "local m = astral.discord.message(1, 2)\nprint(m and m.id)",
        "local m = astral.discord.message(1, 2) or other\nprint(m.id)",
        "local m = astral.discord.message(1, 2)\nm = m ?? {}\nprint(m.id)",
        "local m = astral.discord.message(1, 2)\nlocal m = {}\nprint(m.id)",
        "local m = astral.discord.message(1, 2)\nassert(m)\nprint(m.id)",
        "local m = astral.discord.message(1, 2)\nif ready then print(m.id) end",
        "local fn name(user)\n\treturn user?.name\nend\nname(astral.discord.user(1))",
        "local fn name(user = {})\n\treturn user.name\nend\nname(astral.discord.user(1))",
        "local m = astral.discord.messages(1)\nprint(m.id)",
        "local fn name(user)\n\treturn user.name\nend\nname = other\nname(astral.discord.user(1))",
    ] {
        assert_eq!(marked(source), Vec::<String>::new(), "{source}");
    }
}

#[test]
fn reading_or_calculating_without_a_look_is_marked() {
    for (source, expected) in [
        ("local m = astral.discord.message(1, 2)\nprint(m.id)", "2:m"),
        (
            "local m = astral.discord.message(1, 2)\nlocal n = m[1]",
            "2:m",
        ),
        ("local m = astral.discord.message(1, 2)\nm:go()", "2:m"),
        (
            "local m = astral.discord.message(1, 2)\nprint(\"a\" .. m)",
            "2:m",
        ),
        ("print(astral.discord.message(1, 2).id)", "1:id"),
        (
            "local discord = astral.discord\nlocal m = discord.message(1, 2)\nprint(m.id)",
            "3:m",
        ),
        (
            "astral.events.on(1, fn(event)\n\tlocal m = astral.discord.message(1, 2)\n\tprint(m.id)\nend)",
            "3:m",
        ),
    ] {
        assert_eq!(marked(source), [expected], "{source}");
    }
}

#[test]
#[ignore = "counts what the check says about every addon"]
fn census() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let library =
        std::fs::read_to_string(format!("{root}/packages/sdk/library/astral.lua")).unwrap();
    let missing: Vec<String> = astral_lint::signatures::parse(&library)
        .into_iter()
        .filter(|signature| {
            signature
                .returns
                .as_ref()
                .is_some_and(|kinds| kinds.contains("nil"))
        })
        .map(|signature| signature.path)
        .collect();
    println!("{} functions may find nothing", missing.len());
    let mut folders: Vec<_> = ["plugins", "internal"]
        .iter()
        .flat_map(|kind| std::fs::read_dir(format!("{root}/packages/addons/{kind}")).unwrap())
        .map(|entry| entry.unwrap().path())
        .collect();
    folders.sort();

    for folder in folders {
        let libraries = std::fs::read_dir(folder.join("lib")).into_iter().flatten();
        let files = libraries
            .map(|entry| entry.unwrap().path())
            .chain([folder.join("main.lua")]);

        for file in files {
            let Ok(source) = std::fs::read_to_string(&file) else {
                continue;
            };

            for finding in findings(&source, &|path| missing.iter().any(|known| known == path)) {
                let line = source[..finding.start].matches('\n').count();
                println!(
                    "{}:{} {}\n    {}",
                    file.strip_prefix(root).unwrap().display(),
                    line + 1,
                    source.lines().nth(line).unwrap().trim(),
                    finding.message
                );
            }
        }
    }
}
