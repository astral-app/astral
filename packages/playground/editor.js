import { indentAfter, indentOf } from "./format.js";
import { element } from "./nodes.js";

const KEYWORDS = new Set(
	"and break class continue do else elseif end enum export false fn for function goto if in local new nil not or repeat return switch case default then true until while".split(" "),
);
const BUILTINS = new Set("print pairs ipairs type tostring tonumber select setmetatable getmetatable rawget rawset require pcall xpcall error assert next table string math utf8 coroutine self".split(" "));
const TOKEN = /(--\[(=*)\[[\s\S]*?\]\2\]|--[^\n]*)|(\$?"(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?|\[(=*)\[[\s\S]*?\]\4\])|(\b0x[\da-fA-F]+\b|\b\d+(?:\.\d+)?(?:[eE][-+]?\d+)?\b)|([A-Za-z_]\w*)|(\|[\w,\s]*\|\s*->|\?\?=?|\.\.=?|[+\-*/%^#=<>~]=?|[:.](?=[A-Za-z_]))/g;
const MAX_ITEMS = 12;
const DEDENTING = /^\s*(?:end|else|elseif|until|[)\]}])$/;

function escapeHtml(text) {
	return text.replace(/[&<>]/g, (character) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[character]);
}

function span(kind, text) {
	return `<span class="tok-${kind}">${escapeHtml(text)}</span>`;
}

function wordKind(word, rest) {
	if (KEYWORDS.has(word)) return "keyword";
	if (word === "astral") return "namespace";
	if (BUILTINS.has(word)) return "builtin";
	if (/^[A-Z]/.test(word)) return "type";
	if (/^\s*\(/.test(rest)) return "call";
	return null;
}

export function highlight(source) {
	let html = "";
	let last = 0;
	for (const match of source.matchAll(TOKEN)) {
		html += escapeHtml(source.slice(last, match.index));
		const [token, comment, , string, , number, word, operator] = match;
		const rest = source.slice(match.index + token.length, match.index + token.length + 4);
		const kind = comment ? "comment" : string ? "string" : number ? "number" : word ? wordKind(word, rest) : operator ? "operator" : null;
		html += kind ? span(kind, token) : escapeHtml(token);
		last = match.index + token.length;
	}
	return `${html}${escapeHtml(source.slice(last))}\n`;
}

function docBefore(lines, index) {
	const notes = [];
	for (let line = index - 1; line >= 0 && lines[line].startsWith("---"); line -= 1) {
		const text = lines[line].slice(3).trim();
		if (!text.startsWith("@")) notes.unshift(text);
	}
	return notes.join(" ");
}

function enumMembers(sdk) {
	const enums = new Map();
	for (const match of sdk.matchAll(/^local (\w+) = \{\n([\s\S]*?)\n\}/gm)) {
		enums.set(match[1], [...match[2].matchAll(/^\s*(\w+)\s*=/gm)].map((member) => member[1]));
	}
	return enums;
}

function localMethods(sdk, name) {
	return [...sdk.matchAll(new RegExp(`^function ${name}[.:](\\w+)\\(([^)]*)\\)`, "gm"))].map((match) => ({ name: match[1], params: match[2] }));
}

function localFields(sdk, name) {
	const block = sdk.match(new RegExp(`((?:^---.*\\n)+)local ${name} = \\{\\}$`, "m"));
	if (!block) return [];
	return [...block[1].matchAll(/^---@field (\w+)/gm)].map((match) => match[1]);
}

export function completions(sdk) {
	const entries = new Map();
	const add = (path, kind, detail = "", doc = "") => entries.set(path, { path, kind, detail, doc });
	const lines = sdk.split("\n");
	const enums = enumMembers(sdk);
	lines.forEach((line, index) => {
		const method = line.match(/^function (astral(?:\.\w+)*)[.:](\w+)\(([^)]*)\)/);
		if (method) add(`${method[1]}.${method[2]}`, "function", `(${method[3]})`, docBefore(lines, index));
		const alias = line.match(/^(astral(?:\.\w+)+) = (\w+)$/);
		if (alias) {
			add(alias[1], enums.has(alias[2]) ? "enum" : "table");
			for (const member of enums.get(alias[2]) ?? []) add(`${alias[1]}.${member}`, "value");
			for (const member of localMethods(sdk, alias[2])) add(`${alias[1]}.${member.name}`, "function", `(${member.params})`);
			for (const member of localFields(sdk, alias[2])) add(`${alias[1]}.${member}`, "value");
		}
		const table = line.match(/^(astral(?:\.\w+)+) = \{\}$/);
		if (table) add(table[1], "table");
		const field = line.match(/^(astral(?:\.\w+)+) = (?!\{\}$)(?!\w+$)/);
		if (field) add(field[1], "value");
	});
	add("astral", "table");
	for (const path of [...entries.keys()]) {
		const parts = path.split(".");
		for (let size = 1; size < parts.length; size += 1) {
			const parent = parts.slice(0, size).join(".");
			if (!entries.has(parent)) add(parent, "table");
		}
	}
	return entries;
}

function prefixAt(text, caret) {
	const match = text.slice(0, caret).match(/[A-Za-z_][\w.]*$/);
	return match ? match[0] : "";
}

function candidates(entries, prefix) {
	const cut = prefix.lastIndexOf(".");
	const parent = cut >= 0 ? prefix.slice(0, cut) : "";
	const partial = prefix.slice(cut + 1).toLowerCase();
	const found = [];
	if (!parent) {
		for (const word of [...KEYWORDS, ...BUILTINS, "astral"]) {
			if (word.startsWith(partial) && word !== partial) found.push({ path: word, name: word, kind: word === "astral" ? "table" : "keyword", detail: "", doc: "" });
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

function caretPoint(textarea, caret, measure) {
	const before = textarea.value.slice(0, caret);
	const line = before.split("\n").length - 1;
	const column = before.slice(before.lastIndexOf("\n") + 1).replace(/\t/g, "    ").length;
	const style = getComputedStyle(textarea);
	const lineHeight = parseFloat(style.lineHeight);
	return {
		x: parseFloat(style.paddingLeft) + column * measure - textarea.scrollLeft,
		y: parseFloat(style.paddingTop) + (line + 1) * lineHeight - textarea.scrollTop,
	};
}

function characterWidth(textarea) {
	const context = document.createElement("canvas").getContext("2d");
	const style = getComputedStyle(textarea);
	context.font = `${style.fontSize} ${style.fontFamily}`;
	return context.measureText("M").width;
}

export function attachEditor(textarea, sdk) {
	const entries = completions(sdk);
	const frame = element("div", "code-editor");
	const layer = element("pre", "code-highlight");
	layer.setAttribute("aria-hidden", "true");
	const code = element("code");
	layer.append(code);
	const menu = element("ul", "completions");
	menu.hidden = true;
	const gutter = element("div", "code-gutter");
	const numbers = element("div", "code-numbers");
	gutter.append(numbers);
	const marks = element("div", "code-marks");
	textarea.replaceWith(frame);
	textarea.setAttribute("wrap", "off");
	frame.append(gutter, marks, layer, textarea, menu);
	const popup = { items: [], selected: 0, prefix: "" };
	let problems = [];

	const lineHeight = () => parseFloat(getComputedStyle(textarea).lineHeight);

	const paintGutter = () => {
		const count = textarea.value.split("\n").length;
		const byLine = new Map();
		for (const problem of problems) if (!byLine.has(problem.line)) byLine.set(problem.line, problem);
		numbers.replaceChildren(
			...Array.from({ length: count }, (_, index) => {
				const problem = byLine.get(index + 1);
				const row = element("div", problem ? `line-number has-${problem.severity}` : "line-number", String(index + 1));
				if (problem) row.title = problem.message;
				return row;
			}),
		);
		const height = lineHeight();
		const top = parseFloat(getComputedStyle(textarea).paddingTop);
		marks.replaceChildren(
			...[...byLine.values()]
				.filter((problem) => problem.severity !== "info")
				.map((problem) => {
					const band = element("div", `code-mark mark-${problem.severity}`);
					band.style.top = `${top + (problem.line - 1) * height}px`;
					band.style.height = `${height}px`;
					return band;
				}),
		);
	};

	const sync = () => {
		layer.scrollTop = textarea.scrollTop;
		layer.scrollLeft = textarea.scrollLeft;
		numbers.style.transform = `translateY(${-textarea.scrollTop}px)`;
		marks.style.transform = `translateY(${-textarea.scrollTop}px)`;
	};

	const paint = () => {
		code.innerHTML = highlight(textarea.value);
		paintGutter();
		sync();
	};

	const lineStart = (caret) => textarea.value.lastIndexOf("\n", caret - 1) + 1;

	const newline = () => {
		const caret = textarea.selectionStart;
		const indent = indentAfter(textarea.value.slice(0, caret));
		textarea.setRangeText(`\n${indent}`, caret, textarea.selectionEnd, "end");
		textarea.dispatchEvent(new Event("input", { bubbles: true }));
	};

	const dedent = () => {
		const caret = textarea.selectionStart;
		const start = lineStart(caret);
		const end = textarea.value.indexOf("\n", caret);
		const line = textarea.value.slice(start, end < 0 ? undefined : end);
		if (!DEDENTING.test(line)) return;
		const indent = indentOf(textarea.value.slice(0, Math.max(0, start - 1)), line.trim());
		const current = /^\s*/.exec(line)[0];
		if (current === indent) return;
		textarea.setRangeText(indent, start, start + current.length, "end");
		textarea.selectionStart = textarea.selectionEnd = caret - current.length + indent.length;
		paint();
	};

	const replace = (text) => {
		if (text === textarea.value) return;
		const caret = textarea.selectionStart;
		const line = textarea.value.slice(0, caret).split("\n").length - 1;
		const column = caret - lineStart(caret);
		const scroll = textarea.scrollTop;
		textarea.focus();
		textarea.select();
		if (!document.execCommand("insertText", false, text)) textarea.value = text;
		const lines = text.split("\n");
		const offset = lines.slice(0, line).reduce((total, value) => total + value.length + 1, 0);
		const position = offset + Math.min(column, (lines[line] ?? "").length);
		textarea.selectionStart = textarea.selectionEnd = position;
		textarea.scrollTop = scroll;
		paint();
	};

	const reveal = (line) => {
		const lines = textarea.value.split("\n");
		const offset = lines.slice(0, line - 1).reduce((total, value) => total + value.length + 1, 0);
		textarea.focus();
		textarea.selectionStart = textarea.selectionEnd = offset + /^\s*/.exec(lines[line - 1] ?? "")[0].length;
		textarea.scrollTop = Math.max(0, (line - 4) * lineHeight());
		sync();
	};

	const close = () => {
		menu.hidden = true;
		popup.items = [];
	};

	const drawMenu = () => {
		menu.replaceChildren(
			...popup.items.map((item, index) => {
				const row = element("li", index === popup.selected ? "selected" : null);
				row.append(element("span", `completion-kind kind-${item.kind}`, item.kind[0]), element("span", "completion-name", item.name), element("span", "completion-detail", item.detail));
				if (item.doc) row.title = item.doc;
				row.addEventListener("mousedown", (event) => {
					event.preventDefault();
					popup.selected = index;
					accept();
				});
				return row;
			}),
		);
		const chosen = popup.items[popup.selected];
		if (chosen?.doc) menu.append(element("li", "completion-doc", chosen.doc));
	};

	const open = (forced) => {
		const caret = textarea.selectionStart;
		const prefix = prefixAt(textarea.value, caret);
		if (!forced && (prefix.length < 2 || !/[.\w]$/.test(prefix))) return close();
		popup.items = candidates(entries, prefix);
		popup.prefix = prefix;
		popup.selected = 0;
		if (popup.items.length === 0) return close();
		const point = caretPoint(textarea, caret, characterWidth(textarea));
		menu.style.left = `${Math.max(0, point.x)}px`;
		menu.style.top = `${point.y + 4}px`;
		menu.hidden = false;
		drawMenu();
	};

	function accept() {
		const item = popup.items[popup.selected];
		if (!item) return close();
		const partial = popup.prefix.slice(popup.prefix.lastIndexOf(".") + 1);
		const caret = textarea.selectionStart;
		const insertion = item.kind === "function" ? `${item.name}(` : item.name;
		textarea.setRangeText(insertion, caret - partial.length, caret, "end");
		close();
		textarea.dispatchEvent(new Event("input", { bubbles: true }));
	}

	textarea.addEventListener(
		"keydown",
		(event) => {
			if (event.key === " " && event.ctrlKey) {
				event.preventDefault();
				open(true);
				return;
			}
			if (menu.hidden) {
				if (event.key === "Enter" && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey && !event.isComposing) {
					event.preventDefault();
					newline();
				}
				return;
			}
			const moves = { ArrowDown: 1, ArrowUp: -1 };
			if (event.key in moves) {
				popup.selected = (popup.selected + moves[event.key] + popup.items.length) % popup.items.length;
				drawMenu();
			} else if (event.key === "Enter" || event.key === "Tab") accept();
			else if (event.key === "Escape") close();
			else return;
			event.preventDefault();
			event.stopImmediatePropagation();
		},
		true,
	);
	textarea.addEventListener("input", (event) => {
		paint();
		if (event.isTrusted && event.inputType === "insertText") dedent();
		if (event.isTrusted && (event.inputType ?? "").startsWith("insert")) open(false);
		else if (event.isTrusted) close();
	});
	textarea.addEventListener("scroll", () => {
		sync();
		close();
	});
	textarea.addEventListener("blur", () => setTimeout(close, 100));
	textarea.addEventListener("click", close);
	paint();
	return {
		refresh: paint,
		replace,
		reveal,
		setProblems(next) {
			problems = next;
			paintGutter();
			sync();
		},
	};
}
