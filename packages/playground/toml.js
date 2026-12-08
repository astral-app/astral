function parseValue(text) {
	const value = text.trim();
	if (value.startsWith('"')) return JSON.parse(value);
	if (value.startsWith("[")) {
		const inner = value.slice(1, -1).trim();
		if (inner === "") return [];
		return splitTopLevel(inner).map(parseValue);
	}
	if (value === "true" || value === "false") return value === "true";
	const number = Number(value);
	return Number.isNaN(number) ? value : number;
}

function splitTopLevel(text) {
	const parts = [];
	let depth = 0;
	let quoted = false;
	let start = 0;
	for (let index = 0; index < text.length; index += 1) {
		const character = text[index];
		if (character === '"' && text[index - 1] !== "\\") quoted = !quoted;
		if (quoted) continue;
		if (character === "[") depth += 1;
		if (character === "]") depth -= 1;
		if (character === "," && depth === 0) {
			parts.push(text.slice(start, index));
			start = index + 1;
		}
	}
	const last = text.slice(start);
	if (last.trim() !== "") parts.push(last);
	return parts;
}

function stripComment(line) {
	let quoted = false;
	for (let index = 0; index < line.length; index += 1) {
		if (line[index] === '"' && line[index - 1] !== "\\") quoted = !quoted;
		if (line[index] === "#" && !quoted) return line.slice(0, index);
	}
	return line;
}

function tableAt(root, path, append) {
	let table = root;
	path.forEach((key, index) => {
		const last = index === path.length - 1;
		if (last && append) {
			table[key] = Array.isArray(table[key]) ? table[key] : [];
			table[key].push({});
			table = table[key].at(-1);
			return;
		}
		const next = table[key];
		if (Array.isArray(next)) table = next.at(-1);
		else {
			table[key] = next && typeof next === "object" ? next : {};
			table = table[key];
		}
	});
	return table;
}

function keyPath(text) {
	return text.split(".").map((part) => part.trim().replace(/^"|"$/g, ""));
}

export function parseToml(text) {
	const root = {};
	let table = root;
	for (const raw of text.split("\n")) {
		const line = stripComment(raw).trim();
		if (line === "") continue;
		const arrayTable = line.match(/^\[\[(.+)\]\]$/);
		const plainTable = line.match(/^\[(.+)\]$/);
		if (arrayTable) table = tableAt(root, keyPath(arrayTable[1]), true);
		else if (plainTable) table = tableAt(root, keyPath(plainTable[1]), false);
		else {
			const equals = line.indexOf("=");
			if (equals < 0) continue;
			const path = keyPath(line.slice(0, equals));
			const target = path.length > 1 ? tableAt(table, path.slice(0, -1), false) : table;
			target[path.at(-1)] = parseValue(line.slice(equals + 1));
		}
	}
	return root;
}

function formatKey(key) {
	return /^[A-Za-z0-9_-]+$/.test(key) ? key : JSON.stringify(key);
}

function formatValue(value) {
	if (Array.isArray(value)) return `[${value.map(formatValue).join(", ")}]`;
	if (typeof value === "string") return JSON.stringify(value);
	if (typeof value === "number") return Number.isInteger(value) ? String(value) : String(Math.round(value * 1000) / 1000);
	return String(value);
}

function isTable(value) {
	return value !== null && typeof value === "object" && !Array.isArray(value);
}

function isTableArray(value) {
	return Array.isArray(value) && value.length > 0 && value.every(isTable);
}

function writeTable(lines, table, path) {
	const scalars = Object.entries(table).filter(([, value]) => value !== undefined && !isTable(value) && !isTableArray(value));
	if (path.length > 0 && scalars.length > 0) lines.push("", `[${path.map(formatKey).join(".")}]`);
	for (const [key, value] of scalars) lines.push(`${formatKey(key)} = ${formatValue(value)}`);
	for (const [key, value] of Object.entries(table)) {
		if (isTable(value)) writeTable(lines, value, [...path, key]);
	}
	for (const [key, value] of Object.entries(table)) {
		if (!isTableArray(value)) continue;
		for (const entry of value) {
			lines.push("", `[[${[...path, key].map(formatKey).join(".")}]]`);
			for (const [field, item] of Object.entries(entry)) {
				if (item !== undefined) lines.push(`${formatKey(field)} = ${formatValue(item)}`);
			}
		}
	}
}

export function stringifyToml(table) {
	const lines = [];
	writeTable(lines, table, []);
	return `${lines.join("\n").replace(/^\n+/, "")}\n`;
}
