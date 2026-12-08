import { codeMask, format } from "./format.js";

const ALLOWED_FIELDS = new Set(["astral.on_stop", "astral.id", "astral.api", "astral.version"]);
const SEVERITY_ORDER = { error: 0, warning: 1, info: 2 };

function lineOf(text, index) {
	return text.slice(0, index).split("\n").length;
}

function plutoProblems(warnings) {
	return warnings.flatMap((block) => {
		const head = block.match(/main\.lua:(\d+): (.*)/);
		if (!head) return [];
		const detail = block.match(/here: (.*)/)?.[1];
		return [{ line: Number(head[1]), severity: "warning", message: detail ? `${head[2]}: ${detail}` : head[2] }];
	});
}

function errorProblems(error) {
	const head = String(error ?? "").match(/main\.lua:(\d+): ([^\n]*)/);
	if (!head) return [];
	return [{ line: Number(head[1]), severity: "error", message: head[2] }];
}

function longKeywordProblems(source, mask) {
	return [...mask.matchAll(/\bfunction\b/g)]
		.filter((match) => !/[.:]\s*$/.test(mask.slice(0, match.index)))
		.map((match) => ({ line: lineOf(source, match.index), severity: "warning", message: "Write fn instead of function" }));
}

function hasChildren(prefix, entries) {
	for (const path of entries.keys()) if (path.startsWith(`${prefix}.`)) return true;
	return false;
}

function unknownPath(path, entries) {
	const parts = path.split(".");
	for (let size = 2; size <= parts.length; size += 1) {
		const prefix = parts.slice(0, size).join(".");
		if (ALLOWED_FIELDS.has(prefix)) return undefined;
		const entry = entries.get(prefix);
		if (!entry) return prefix;
		if (entry.kind === "function" || entry.kind === "value" || !hasChildren(prefix, entries)) return undefined;
	}
	return undefined;
}

function apiProblems(source, mask, entries) {
	const problems = [];
	for (const match of mask.matchAll(/(?<![\w.:])astral(?:\.[A-Za-z_]\w*)+/g)) {
		const unknown = unknownPath(match[0], entries);
		if (unknown) problems.push({ line: lineOf(source, match.index), severity: "error", message: `${unknown} is not part of the astral API` });
	}
	return problems;
}

function formatProblems(source) {
	const expected = format(source).split("\n");
	const actual = source.split("\n");
	const problems = [];
	actual.forEach((line, index) => {
		if (index < expected.length && line !== expected[index] && line.trim() === expected[index].trim()) {
			problems.push({ line: index + 1, severity: "info", message: "Indentation differs from astral format" });
		}
	});
	if (/[ \t]+$/m.test(source)) {
		actual.forEach((line, index) => {
			if (/\S[ \t]+$/.test(line)) problems.push({ line: index + 1, severity: "info", message: "Trailing whitespace" });
		});
	}
	return problems;
}

export function lint(source, { entries, warnings = [], error } = {}) {
	const mask = codeMask(source);
	const problems = [
		...errorProblems(error),
		...plutoProblems(warnings),
		...longKeywordProblems(source, mask),
		...(entries ? apiProblems(source, mask, entries) : []),
		...formatProblems(source),
	];
	const seen = new Set();
	return problems
		.filter((problem) => {
			const key = `${problem.line}:${problem.message}`;
			if (seen.has(key)) return false;
			seen.add(key);
			return true;
		})
		.sort((left, right) => left.line - right.line || SEVERITY_ORDER[left.severity] - SEVERITY_ORDER[right.severity]);
}
