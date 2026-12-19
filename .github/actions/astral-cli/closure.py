import pathlib, sys, tomllib

root = pathlib.Path.cwd()
workspace = tomllib.loads((root / "Cargo.toml").read_text())
shared = workspace.get("workspace", {}).get("dependencies", {})

def manifest(folder):
    return tomllib.loads((folder / "Cargo.toml").read_text())

def local_dependencies(folder):
    data = manifest(folder)
    sections = [data.get("dependencies", {}), data.get("build-dependencies", {})]
    for target in data.get("target", {}).values():
        sections += [target.get("dependencies", {}), target.get("build-dependencies", {})]
    for section in sections:
        for name, spec in section.items():
            if isinstance(spec, dict) and spec.get("workspace"):
                spec = shared.get(name, {})
                base = root
            else:
                base = folder
            if isinstance(spec, dict) and "path" in spec:
                yield (base / spec["path"]).resolve()

seen = set()
queue = [(root / sys.argv[1]).resolve()]
while queue:
    folder = queue.pop()
    if folder in seen:
        continue
    seen.add(folder)
    queue.extend(local_dependencies(folder))
print("\n".join(sorted(str(folder.relative_to(root)) for folder in seen)))
