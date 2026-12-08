import type { ApiEntry } from "../engine/tools.ts";

export const KEYWORDS = new Set(
	"and break class continue do else elseif end enum export false fn for function goto if in local new nil not or repeat return switch case default then true until while".split(" "),
);
export const BUILTINS = new Set("print pairs ipairs type tostring tonumber select setmetatable getmetatable rawget rawset require pcall xpcall error assert next table string math utf8 coroutine self".split(" "));
const TOKEN = /(--\[(=*)\[[\s\S]*?\]\2\]|--[^\n]*)|(\$?"(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?|\[(=*)\[[\s\S]*?\]\4\])|(\b0x[\da-fA-F]+\b|\b\d+(?:\.\d+)?(?:[eE][-+]?\d+)?\b)|([A-Za-z_]\w*)|(\|[\w,\s]*\|\s*->|\?\?=?|\.\.=?|[+\-*/%^#=<>~]=?|[:.](?=[A-Za-z_]))/g;
const MAX_ITEMS = 12;

export type Candidate = ApiEntry & { name: string };

function escapeHtml(text: string) {
	return text.replace(/[&<>]/g, (character) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[character] ?? character);
}

function wordKind(word: string, rest: string) {
	if (KEYWORDS.has(word)) return "keyword";
	if (word === "astral") return "namespace";
	if (BUILTINS.has(word)) return "builtin";
	if (/^[A-Z]/.test(word)) return "type";
	if (/^\s*\(/.test(rest)) return "call";
	return null;
}

export function highlight(source: string): string {
	let html = "";
	let last = 0;
	for (const match of source.matchAll(TOKEN)) {
		const index = match.index ?? 0;
		html += escapeHtml(source.slice(last, index));
		const [token, comment, , string, , number, word, operator] = match;
		const rest = source.slice(index + token.length, index + token.length + 4);
		const kind = comment ? "comment" : string ? "string" : number ? "number" : word ? wordKind(word, rest) : operator ? "operator" : null;
		html += kind ? `<span class="tok-${kind}">${escapeHtml(token)}</span>` : escapeHtml(token);
		last = index + token.length;
	}
	return `${html}${escapeHtml(source.slice(last))}\n`;
}

export function prefixAt(text: string, caret: number): string {
	return text.slice(0, caret).match(/[A-Za-z_][\w.]*$/)?.[0] ?? "";
}

export function candidates(entries: Map<string, ApiEntry>, prefix: string): Candidate[] {
	const cut = prefix.lastIndexOf(".");
	const parent = cut >= 0 ? prefix.slice(0, cut) : "";
	const partial = prefix.slice(cut + 1).toLowerCase();
	const found: Candidate[] = [];
	if (!parent) {
		for (const word of [...KEYWORDS, ...BUILTINS, "astral"]) {
			if (word.startsWith(partial) && word !== partial) found.push({ path: word, name: word, kind: word === "astral" ? "table" : "value", detail: "", doc: "" });
		}
		return found.slice(0, MAX_ITEMS);
	}
	for (const entry of entries.values()) {
		const name = entry.path.slice(parent.length + 1);
		if (!entry.path.startsWith(`${parent}.`) || name.includes(".")) continue;
		if (name.toLowerCase().startsWith(partial)) found.push({ ...entry, name });
	}
	return found.sort((left, right) => left.name.localeCompare(right.name)).slice(0, MAX_ITEMS);
}
