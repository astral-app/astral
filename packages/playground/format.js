import { engine } from "./engine.js";

export function format(source) {
	return engine.tool("format", source);
}

export function indentAfter(textBefore) {
	return engine.tool("indent_after", textBefore);
}

export function indentOf(textBefore, line) {
	return engine.tool("indent_of", JSON.stringify([textBefore, line]));
}
