// Reads the LuaLS annotations the SDK is written in into the model the reference pages come from.
// It understands the subset `packages/sdk/library/*.lua` uses.

export type LuaType = string;
export type LuaParam = { name: string; type: LuaType; optional: boolean; doc: string };
export type LuaReturn = { type: LuaType; name?: string; doc: string };
export type LuaFunction = {
	/** As written after `function`: `astral.ui.toast`, `Color:opaque`. */
	name: string;
	/** Who owns it: a namespace (`astral.ui`) or a class (`astral.Color`). */
	owner: string;
	method: boolean;
	params: LuaParam[];
	returns: LuaReturn[];
	generics: string[];
	doc: string;
	line: number;
};
export type LuaField = { name: string; type: LuaType; optional: boolean; doc: string };
export type LuaClass = {
	name: string;
	parent?: string;
	doc: string;
	fields: LuaField[];
	overloads: string[];
	methods: LuaFunction[];
	/** The namespace it was declared under, for grouping; empty before `astral = {}`. */
	namespace: string;
	line: number;
};
export type LuaEnum = {
	name: string;
	doc: string;
	members: { key: string; value: string; doc: string }[];
	line: number;
};
export type LuaAlias = {
	name: string;
	type: LuaType;
	doc: string;
	variants: { value: string; doc: string }[];
	line: number;
};
export type LuaNamespace = {
	name: string;
	doc: string;
	functions: LuaFunction[];
	fields: LuaField[];
	line: number;
};
export type LuaLibrary = {
	file: string;
	namespaces: LuaNamespace[];
	classes: LuaClass[];
	enums: LuaEnum[];
	aliases: LuaAlias[];
};

type Named = { name: string; optional: boolean; type: string; doc: string };
type Tag = { tag: string; rest: string };
type Block = { doc: string[]; tags: Tag[]; line: number };

/**
 * Reads one type off the front of `text`; types may hold spaces inside brackets or after `:`, `|` and `,`.
 * @param text An annotation's text after its tag.
 * @returns The type and the text after it.
 */
export function readType(text: string): [type: string, rest: string] {
	let depth = 0;
	let quote = '';
	let i = 0;

	for (; i < text.length; i++) {
		const char = text[i];

		if (quote) {
			if (char === quote) {
				quote = '';
			}

			continue;
		}

		if (char === '"' || char === "'") {
			quote = char;
		} else if ('{([<'.includes(char)) {
			depth++;
		} else if ('})]>'.includes(char)) {
			depth--;
		} else if (char === ' ' && depth === 0) {
			const before = text.slice(0, i).trimEnd().at(-1);
			const after = text.slice(i).trimStart()[0];

			if (before === ':' || before === '|' || after === '|') {
				continue;
			}

			break;
		}
	}

	return [text.slice(0, i).trim(), text.slice(i).trim()];
}

/** Splits at top-level commas. */
function splitTop(text: string): string[] {
	const parts: string[] = [];
	let depth = 0;
	let start = 0;

	for (let i = 0; i < text.length; i++) {
		const char = text[i];

		if ('{([<'.includes(char)) {
			depth++;
		} else if ('})]>'.includes(char)) {
			depth--;
		} else if (char === ',' && depth === 0) {
			parts.push(text.slice(start, i));
			start = i + 1;
		}
	}

	parts.push(text.slice(start));

	return parts.map((part) => part.trim()).filter(Boolean);
}

const cleanDoc = (text: string) => text.replace(/^#\s*/, '').trim();

function readNamed(rest: string): Named {
	const [rawName, after] = [
		rest.split(/\s+/, 1)[0],
		rest.slice(rest.split(/\s+/, 1)[0].length).trim(),
	];
	const [type, doc] = readType(after);
	const optional = rawName.endsWith('?') || type.endsWith('?');

	return { name: rawName.replace(/\?$/, ''), optional, type, doc: cleanDoc(doc) };
}

function readReturns(rest: string): LuaReturn[] {
	const [first, tail] = readType(rest);

	// `---@return integer red, integer green`: several returns on one line.
	if (tail.startsWith(',') || /^\w+\s*,/.test(tail)) {
		return splitTop(rest).map((part) => {
			const [type, name] = readType(part);

			return { type, name: name || undefined, doc: '' };
		});
	}

	const [name, ...doc] = tail.split(/\s+/);
	const isName = name && /^[A-Za-z_]\w*$/.test(name);

	return [
		{
			type: first,
			name: isName ? name : undefined,
			doc: cleanDoc(isName ? doc.join(' ') : tail),
		},
	];
}

const startsBlock = new Set(['class', 'alias', 'enum']);

/**
 * Parses one library file.
 * @param source The file's Lua.
 * @param file Its repository-relative path.
 * @returns Its namespaces, classes, enums and aliases.
 */
export function parseLibrary(source: string, file: string): LuaLibrary {
	const lib: LuaLibrary = { file, namespaces: [], classes: [], enums: [], aliases: [] };
	const locals = new Map<string, string>();
	const classes = new Map<string, LuaClass>();
	const namespaces = new Map<string, LuaNamespace>();
	let namespace = '';
	let block: Block = { doc: [], tags: [], line: 0 };
	const lines = source.split('\n');

	function ensureNamespace(name: string, line: number, doc = ''): LuaNamespace {
		let entry = namespaces.get(name);

		if (!entry) {
			entry = { name, doc, functions: [], fields: [], line };
			namespaces.set(name, entry);
			lib.namespaces.push(entry);
		} else if (doc && !entry.doc) {
			entry.doc = doc;
		}

		return entry;
	}

	const tag = (name: string) => block.tags.find((entry) => entry.tag === name);

	/** A block naming a class or alias with no declaration after it stands alone. */
	function flushStandalone(): void {
		const classTag = tag('class');

		if (classTag) {
			addClass(classTag.rest, block);
		}

		const aliasTag = tag('alias');

		if (aliasTag) {
			addAlias(aliasTag.rest, block);
		}

		block = { doc: [], tags: [], line: 0 };
	}

	function addClass(rest: string, from: Block): LuaClass {
		const head = rest.replace(/^\([^)]*\)\s*/, '');
		const [name, parent] = head.split(/\s*:\s*/);
		const existing = classes.get(name);
		const entry: LuaClass = existing ?? {
			name,
			parent: parent?.trim() || undefined,
			doc: from.doc.join('\n'),
			fields: [],
			overloads: [],
			methods: [],
			namespace,
			line: from.line,
		};

		for (const field of from.tags.filter((t) => t.tag === 'field'))
			entry.fields.push(readNamed(field.rest));

		for (const overload of from.tags.filter((t) => t.tag === 'overload'))
			entry.overloads.push(overload.rest);

		if (!existing) {
			classes.set(name, entry);
			lib.classes.push(entry);
		}

		return entry;
	}

	function addAlias(rest: string, from: Block): void {
		const [name, type] = readType(rest);

		lib.aliases.push({
			name,
			type,
			doc: from.doc.join('\n'),
			variants: from.tags
				.filter((t) => t.tag === '|')
				.map((t) => {
					const [value, doc] = t.rest.split(/\s*#\s*/, 2);

					return { value: value.trim(), doc: doc?.trim() ?? '' };
				}),
			line: from.line,
		});
	}

	for (let index = 0; index < lines.length; index++) {
		const raw = lines[index];
		const line = raw.trim();
		const number = index + 1;

		if (line.startsWith('---')) {
			const body = line.slice(3);

			if (body.startsWith('@meta')) {
				continue;
			}

			const tagMatch =
				/^@(\w+)\s*(.*)$/.exec(body) ??
				(body.startsWith('|') ? [body, '|', body.slice(1).trim()] : null);

			if (tagMatch) {
				const name = tagMatch[1];
				// A new class or alias, or a function's tags after a class's fields, starts a new block.
				const hasDecl = block.tags.some((t) => startsBlock.has(t.tag));

				if (
					(startsBlock.has(name) && block.tags.length) ||
					((name === 'param' || name === 'return' || name === 'generic') && hasDecl)
				) {
					flushStandalone();
				}

				if (!block.line) {
					block.line = number;
				}

				block.tags.push({ tag: name, rest: tagMatch[2] });
			} else {
				// Prose after tags begins the next declaration's description.
				if (block.tags.length) {
					flushStandalone();
				}

				if (!block.line) {
					block.line = number;
				}

				block.doc.push(body.trim());
			}

			continue;
		}

		const fn = /^function\s+([\w.]+)([.:])(\w+)\s*\(([^)]*)\)/.exec(line);

		if (fn) {
			const [, base, sep, member, args] = fn;
			const classFor = locals.get(base);
			const owner = classFor ?? base;
			const params = block.tags
				.filter((t) => t.tag === 'param')
				.map((t) => readNamed(t.rest));

			// Undocumented parameters still appear, typed `any`.
			for (const arg of args
				.split(',')
				.map((a) => a.trim())
				.filter(Boolean)) {
				if (!params.some((param) => param.name === arg)) {
					params.push({ name: arg, type: 'any', optional: false, doc: '' });
				}
			}

			const entry: LuaFunction = {
				name: `${classFor ? classFor.split('.').at(-1) : base}${sep}${member}`,
				owner,
				method: sep === ':',
				params,
				returns: block.tags
					.filter((t) => t.tag === 'return')
					.flatMap((t) => readReturns(t.rest)),
				generics: block.tags.filter((t) => t.tag === 'generic').map((t) => t.rest),
				doc: block.doc.join('\n'),
				line: block.line || number,
			};

			if (classFor) {
				classes.get(classFor)?.methods.push(entry);
			} else {
				ensureNamespace(owner, number).functions.push(entry);
			}

			block = { doc: [], tags: [], line: 0 };
			continue;
		}

		const local = /^local\s+(\w+)\s*=\s*\{(\}?)/.exec(line);

		if (local) {
			const classTag = tag('class');
			const enumTag = tag('enum');

			if (classTag) {
				locals.set(local[1], addClass(classTag.rest, block).name);
			}

			if (enumTag) {
				const members: LuaEnum['members'] = [];

				for (
					index++;
					index < lines.length && !lines[index].trim().startsWith('}');
					index++
				) {
					const member = /^\s*\[?"?(\w+)"?\]?\s*=\s*([^,]+?),?\s*(?:--\s*(.*))?$/.exec(
						lines[index],
					);

					if (member) {
						members.push({
							key: member[1],
							value: member[2].trim(),
							doc: member[3]?.trim() ?? '',
						});
					}
				}

				lib.enums.push({
					name: enumTag.rest.trim(),
					doc: block.doc.join('\n'),
					members,
					line: block.line || number,
				});
			}

			block = { doc: [], tags: [], line: 0 };
			continue;
		}

		const assign = /^([a-z]\w*(?:\.\w+)*)\s*=\s*(.*)$/.exec(line);

		if (assign) {
			const [, target, value] = assign;
			const typeTag = tag('type');
			const classTag = tag('class');

			if (value === '{}' && !typeTag) {
				namespace = target;
				const entry = ensureNamespace(target, block.line || number, block.doc.join('\n'));

				// `---@class astral` names the namespace's own fields.
				if (classTag) {
					for (const field of block.tags.filter((t) => t.tag === 'field'))
						entry.fields.push(readNamed(field.rest));
				}
			} else if (typeTag && target.includes('.')) {
				const owner = target.slice(0, target.lastIndexOf('.'));

				ensureNamespace(owner, number).fields.push({
					name: target.slice(owner.length + 1),
					type: readType(typeTag.rest)[0],
					optional: false,
					doc: block.doc.join('\n'),
				});
			}

			block = { doc: [], tags: [], line: 0 };
			continue;
		}

		if (!line) {
			flushStandalone();
		}
	}

	flushStandalone();

	return lib;
}
