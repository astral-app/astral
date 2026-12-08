import { engine } from "./engine.js";

export function lint(source, { entries, warnings = [], error } = {}) {
	const known = entries ? [...entries.values()].map((entry) => [entry.path, entry.kind]) : null;
	return engine.tool("lint", JSON.stringify({ source, entries: known, warnings, error: error ?? null }));
}
