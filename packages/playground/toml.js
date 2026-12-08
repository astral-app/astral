import { engine } from "./engine.js";

export function parseToml(text) {
	return engine.tool("toml_parse", text);
}

export function stringifyToml(table) {
	return engine.tool("toml_stringify", JSON.stringify(table));
}
