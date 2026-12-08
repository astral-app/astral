const SKIPPED = /--\[(=*)\[[\s\S]*?\]\1\]|--[^\n]*|\$?"(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?|\[(=*)\[[\s\S]*?\]\2\]/g;
const OPENERS = new Set(["fn", "function", "do", "then", "repeat", "class", "begin"]);
const CLOSERS = new Set(["end", "until"]);
const CONTINUES_AFTER = /(?:^(?:if|elseif|while)|[^=~<>!]=|\b(?:and|or|not)|\.\.|[+\-*/%^<>]|==|~=|!=)$/;
const CONTINUES_BEFORE = /^(?:and|or)\b|^(?:\.\.|==|~=|!=|<<|>>|[+\-*/%^<>|&])|^[.:](?=[A-Za-z_])/;
const BRACKETS = { "(": 1, "[": 1, "{": 1, ")": -1, "]": -1, "}": -1 };

export function codeMask(source) {
	return source.replace(SKIPPED, (match) => match.replace(/[^\n]/g, " "));
}

function valueMask(source) {
	return source.replace(SKIPPED, (match) => match.replace(/[^\n]/g, match.startsWith("--") ? " " : "x"));
}

function multilineSpans(source) {
	const inside = new Set();
	for (const match of source.matchAll(SKIPPED)) {
		if (!match[0].includes("\n")) continue;
		const first = source.slice(0, match.index).split("\n").length;
		const lines = match[0].split("\n").length;
		for (let line = first + 1; line < first + lines; line += 1) inside.add(line);
	}
	return inside;
}

function lineTokens(maskLine) {
	return [...maskLine.matchAll(/[A-Za-z_]\w*|[()[\]{}]/g)].map((match) => ({
		text: match[0],
		before: maskLine.slice(0, match.index),
		after: maskLine.slice(match.index + match[0].length),
	}));
}

function isMember(token) {
	const word = /^\w/.test(token.text);
	const key = word && /^\s*=(?!=)/.test(token.after);
	const field = word && /[.:]\s*$/.test(token.before) && !/\.\.\s*$/.test(token.before);
	return key || field;
}

function kinds(maskLine) {
	return lineTokens(maskLine)
		.filter((token) => !isMember(token))
		.map((token) => {
			const bracket = BRACKETS[token.text] ?? 0;
			if (CLOSERS.has(token.text) || bracket < 0) return "close";
			if (token.text === "else") return "else";
			if (token.text === "elseif") return "elseif";
			if (OPENERS.has(token.text) || bracket > 0) return "open";
			return "other";
		});
}

function closeOne(stack) {
	if (stack.length === 0) return;
	stack.at(-1).count -= 1;
	if (stack.at(-1).count <= 0) stack.pop();
}

function width(stack, size = stack.length) {
	return stack.slice(0, size).reduce((total, entry) => total + entry.width, 0);
}

function step(stack, maskLine, continued = false) {
	const tokens = kinds(maskLine);
	let index = 0;
	let middle = false;
	const before = stack.length;
	const widths = stack.map((entry) => entry.width);
	let touched = 0;
	while (index < tokens.length && ["close", "else", "elseif"].includes(tokens[index])) {
		if (tokens[index] === "else") middle = true;
		else {
			const depth = stack.length;
			const top = stack.at(-1);
			closeOne(stack);
			if (stack.length === depth && top !== undefined && touched === before - depth) touched += 1;
			if (stack.length < depth) touched = Math.max(touched, before - stack.length);
		}
		if (tokens[index] === "elseif") middle = false;
		index += 1;
	}
	const kept = before - touched;
	const opener = touched > 0 ? widths[kept] - 1 : 0;
	const indent = Math.max(0, widths.slice(0, kept).reduce((total, value) => total + value, 0) + opener - (middle ? 1 : 0));
	let opened = 0;
	for (; index < tokens.length; index += 1) {
		if (tokens[index] === "open") opened += 1;
		else if (tokens[index] === "close" || tokens[index] === "elseif") {
			if (opened > 0) opened -= 1;
			else closeOne(stack);
		}
	}
	const reopened = touched > 0 && stack.length === before - touched + 1;
	if (opened > 0 && reopened) stack.at(-1).count += opened;
	else if (opened > 0) stack.push({ count: opened, width: continued ? 2 : 1 });
	return indent;
}

function renameLongKeyword(source) {
	const mask = codeMask(source);
	let result = "";
	let last = 0;
	for (const match of mask.matchAll(/\bfunction\b/g)) {
		const before = mask.slice(0, match.index);
		if (/[.:]\s*$/.test(before) && !/\.\.\s*$/.test(before)) continue;
		result += source.slice(last, match.index) + "fn";
		last = match.index + "function".length;
	}
	return result + source.slice(last);
}

function keptContinuation(line, computed) {
	const original = /^\t*/.exec(line)[0].length;
	return original > 0 && Math.abs(original - computed) <= 1 ? original : computed;
}

export function format(source) {
	const renamed = renameLongKeyword(source.replace(/\r\n/g, "\n"));
	const lines = renamed.split("\n");
	const maskLines = codeMask(renamed).split("\n");
	const verbatim = multilineSpans(renamed);
	const valueLines = valueMask(renamed).split("\n");
	const stack = [];
	let previous = "";
	const output = lines.map((line, index) => {
		const code = valueLines[index].trim();
		const continued = code !== "" && (CONTINUES_AFTER.test(previous) || CONTINUES_BEFORE.test(code));
		const computed = step(stack, maskLines[index], continued) + (continued ? 1 : 0);
		const indent = continued ? keptContinuation(line, computed) : computed;
		if (code !== "") previous = code;
		if (verbatim.has(index + 1)) return line;
		const text = line.trim();
		return text ? "\t".repeat(indent) + text : "";
	});
	return `${output.join("\n").replace(/\n{3,}/g, "\n\n").replace(/^\n+/, "").trimEnd()}\n`;
}

export function indentAfter(textBefore) {
	const lines = codeMask(textBefore).split("\n");
	const stack = [];
	for (const line of lines) step(stack, line);
	return "\t".repeat(width(stack));
}

export function indentOf(textBefore, line) {
	const stack = [];
	for (const previous of codeMask(textBefore).split("\n")) step(stack, previous);
	return "\t".repeat(step(stack, codeMask(line)));
}
