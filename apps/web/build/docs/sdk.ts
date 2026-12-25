// Writes the SDK reference as MDX from the LuaLS annotations in `packages/sdk/library`, so it
// shares the hand-written pages' pipeline: headings, table of contents and search.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import {
	type LuaClass,
	type LuaFunction,
	type LuaParam,
	type LuaReturn,
	parseLibrary,
} from './lua.ts';
import { parseToml } from '../site-wasm.ts';
import { slugify } from './slug.ts';

export type GeneratedPage = {
	slug: string;
	title: string;
	description: string;
	/** A name from `src/ui/icons.tsx`, as in frontmatter. */
	icon?: string;
	group: string;
	/** Repository-relative file the page is generated from, for "Edit on GitHub". */
	from: string;
	mdx: string;
};

const base = '/docs/sdk';

/** Escapes MDX syntax in prose, leaving code spans alone. */
function prose(text: string): string {
	return text
		.split(/(`[^`]*`)/)
		.map((part, index) => (index % 2 ? part : part.replace(/[{}<>]/g, (char) => `\\${char}`)))
		.join('')
		.trim();
}

/** Prose for a table cell: one line, pipes escaped. */
const cell = (text: string) => prose(text).replace(/\n+/g, ' ').replace(/\|/g, '\\|');

/** Splits a type at its top-level `|`. */
function unionParts(type: string): string[] {
	const parts: string[] = [];
	let depth = 0;
	let start = 0;

	for (let i = 0; i < type.length; i++) {
		const char = type[i];

		if ('{([<'.includes(char)) {
			depth++;
		} else if ('})]>'.includes(char)) {
			depth--;
		} else if (char === '|' && depth === 0) {
			parts.push(type.slice(start, i));
			start = i + 1;
		}
	}

	parts.push(type.slice(start));

	return parts.map((part) => part.trim());
}

class Reference {
	/** Type name → its anchor on the reference pages. */
	links = new Map<string, string>();
	/** Function name → its anchor. */
	functionLinks = new Map<string, string>();

	constructor(
		readonly permissions: Map<string, string>,
		readonly purposes: Map<string, string>,
	) {}

	/** A type as inline code, its known parts linked. */
	type(type: string, inTable = true): string {
		const parts = unionParts(type).map((part) => {
			const name = part.replace(/(\[\]|\?)+$/, '');
			const code = `\`${inTable ? part.replace(/\|/g, '\\|') : part}{:luals}\``;
			const link = this.links.get(name);

			return link ? `[${code}](${link})` : code;
		});

		return parts.join(inTable ? ' \\| ' : ' | ');
	}

	signature(fn: LuaFunction): string {
		const params = fn.params.map(
			(param) =>
				`${param.name}${param.optional && !param.type.endsWith('?') ? '?' : ''}: ${param.type}`,
		);
		const returns = fn.returns.map((entry) => entry.type).join(', ');
		const generics = fn.generics.length ? `<${fn.generics.join(', ')}>` : '';

		return `${fn.name}${generics}(${params.join(', ')})${returns ? `: ${returns}` : ''}`;
	}

	function(fn: LuaFunction, level: '##' | '###'): string {
		const out = [`${level} \`${fn.name}\``, ''];
		const doc = fn.doc || this.purposes.get(fn.name) || '';

		if (doc) {
			out.push(prose(doc), '');
		}

		out.push('```luals', this.signature(fn), '```', '');
		const permission = this.permissions.get(fn.name);

		if (permission) {
			out.push(
				`Needs the [\`${permission}\`](${base}/manifest-permissions#${slugify(permission)}) permission.`,
				'',
			);
		}

		if (fn.params.length) {
			out.push(...this.params(fn.params), '');
		}

		if (fn.returns.length) {
			out.push(this.returns(fn.returns), '');
		}

		return out.join('\n');
	}

	params(params: LuaParam[]): string[] {
		// A description column only when some parameter has one.
		const described = params.some((param) => param.doc);

		return [
			described ? '| Parameter | Type | Description |' : '| Parameter | Type |',
			described ? '| --- | --- | --- |' : '| --- | --- |',
			...params.map(
				(param) =>
					`| \`${param.name}\`${param.optional ? ' (optional)' : ''} | ${this.type(param.type)} |${described ? ` ${cell(param.doc)} |` : ''}`,
			),
		];
	}

	returns(returns: LuaReturn[]): string {
		const parts = returns.map((entry) =>
			[
				this.type(entry.type, false),
				entry.name ? ` \`${entry.name}\`` : '',
				entry.doc ? `: ${prose(entry.doc)}` : '',
			].join(''),
		);

		return `**Returns** ${parts.join(', ')}`;
	}

	fields(fields: LuaClass['fields'], label = 'Field'): string[] {
		if (!fields.length) {
			return [];
		}

		return [
			`| ${label} | Type | Description |`,
			'| --- | --- | --- |',
			...fields.map(
				(field) =>
					`| \`${field.name}\`${field.optional ? ' (optional)' : ''} | ${this.type(field.type)} | ${cell(field.doc)} |`,
			),
			'',
		];
	}

	class(entry: LuaClass): string {
		const out = [`## \`${entry.name}\``, ''];

		if (entry.doc) {
			out.push(prose(entry.doc), '');
		}

		if (entry.parent) {
			out.push(`Extends ${this.type(entry.parent, false)}.`, '');
		}

		if (entry.overloads.length) {
			out.push(
				'```luals',
				...entry.overloads.map((overload) => overload.replace(/^fun/, entry.name)),
				'```',
				'',
			);
		}

		out.push(...this.fields(entry.fields));

		for (const method of entry.methods) out.push(this.function(method, '###'));

		return out.join('\n');
	}
}

function page(
	slug: string,
	title: string,
	description: string,
	group: string,
	from: string,
	body: string[],
	icon?: string,
): GeneratedPage {
	const mdx = body.join('\n').replace(/\n{3,}/g, '\n\n');

	return { slug, title, description, icon, group, from, mdx };
}

/** The API table in `docs/plugins.md` describes calls the annotations leave bare. */
function readPurposes(markdown: string): Map<string, string> {
	const purposes = new Map<string, string>();

	for (const line of markdown.split('\n')) {
		if (!line.startsWith('| `')) {
			continue;
		}

		const cells = line
			.split(/(?<!\\)\|/)
			.slice(1, -1)
			.map((part) => part.trim().replace(/\\\|/g, '|'));

		if (cells.length < 2) {
			continue;
		}

		for (const [name] of cells[0].matchAll(/astral\.[\w.]+(?=\(|`|\/|,)/g))
			if (!purposes.has(name)) {
				purposes.set(name, cells[1]);
			}
	}

	return purposes;
}

const globalsDoc =
	'Functions that every file can call without a table in front. They come with Pluto, the language addons are written in.';

const firstSentence = (text: string) =>
	(/^[^\n]*?[.](?=\s|$)/.exec(text)?.[0] ?? text.split('\n')[0]).trim();

/**
 * Every generated SDK page.
 * @param repo The repository root.
 * @returns The pages, in sidebar order.
 */
/** The page slug of an `astral.*` namespace: `astral.ui` lives at `ui`. */
const namespaceSlug = (name: string) =>
	name === 'astral' ? 'astral' : name.replace(/^astral\./, '').replace(/\./g, '-');

/**
 * Every documented `astral.*` function and the docs URL of its heading, for linking errors and hovers.
 * @param repo The repository root.
 * @returns Docs paths by function name.
 */
export function sdkFunctionLinks(repo: string): Record<string, string> {
	const astral = parseLibrary(
		readFileSync(join(repo, 'packages/sdk/library/astral.lua'), 'utf8'),
		'packages/sdk/library/astral.lua',
	);
	const links: Record<string, string> = {};

	for (const ns of astral.namespaces)
		for (const fn of ns.functions)
			links[fn.name] = `${base}/${namespaceSlug(ns.name)}#${slugify(fn.name)}`;

	return links;
}

export function sdkPages(repo: string): GeneratedPage[] {
	const library = (name: string) =>
		parseLibrary(
			readFileSync(join(repo, 'packages/sdk/library', name), 'utf8'),
			`packages/sdk/library/${name}`,
		);
	const astral = library('astral.lua');
	const discord = library('discord.lua');
	const regex = library('regex.lua');
	const pluto = library('pluto.lua');
	const permissionsToml = parseToml(
		readFileSync(join(repo, 'packages/sdk/permissions.toml'), 'utf8'),
	) as { permissions: Record<string, string> };
	const permissionText = parseToml(
		readFileSync(join(repo, 'crates/base/i18n/en-US.toml'), 'utf8'),
	) as Record<string, string>;
	const permissions = new Map(Object.entries(permissionsToml.permissions));
	const ref = new Reference(
		permissions,
		readPurposes(readFileSync(join(repo, 'docs/plugins.md'), 'utf8')),
	);

	const namespaces = astral.namespaces.filter((ns) => ns.functions.length || ns.fields.length);
	const owned = new Set(namespaces.map((ns) => ns.name));
	// Classes declared before `astral = {}` are the shared core types. Any other class lives on the page of the first
	// namespace whose functions take or return it, else where it was declared.
	const usedBy = new Map<string, string>();

	for (const ns of namespaces) {
		for (const fn of ns.functions) {
			const types = [
				...fn.params.map((param) => param.type),
				...fn.returns.map((entry) => entry.type),
			].join(' ');

			for (const [name] of types.matchAll(/astral\.\w+/g))
				if (!usedBy.has(name)) {
					usedBy.set(name, ns.name);
				}
		}
	}

	const home = (entry: LuaClass) =>
		entry.namespace
			? (usedBy.get(entry.name) ?? (owned.has(entry.namespace) ? entry.namespace : ''))
			: '';
	const classPage = (entry: LuaClass) => (home(entry) ? namespaceSlug(home(entry)) : 'types');

	for (const entry of astral.classes)
		ref.links.set(entry.name, `${base}/${classPage(entry)}#${slugify(entry.name)}`);

	for (const entry of astral.aliases)
		ref.links.set(entry.name, `${base}/types#${slugify(entry.name)}`);

	for (const entry of astral.enums)
		ref.links.set(entry.name, `${base}/enums#${slugify(entry.name)}`);

	for (const lib of [discord, regex]) {
		const slug = lib === discord ? 'discord-types' : 'regex';

		for (const entry of [...lib.classes, ...lib.aliases])
			ref.links.set(entry.name, `${base}/${slug}#${slugify(entry.name)}`);
	}

	for (const ns of namespaces)
		for (const fn of ns.functions)
			ref.functionLinks.set(fn.name, `${base}/${namespaceSlug(ns.name)}#${slugify(fn.name)}`);

	const reference = 'API reference';
	const types = 'Types';
	const builtIn = 'Built into Pluto';
	const pages: GeneratedPage[] = [];

	for (const ns of namespaces) {
		const classes = astral.classes.filter((entry) => home(entry) === ns.name);
		const body = [];

		if (ns.doc) {
			body.push(prose(ns.doc), '');
		}

		body.push(...ref.fields(ns.fields, 'Value'));

		for (const fn of ns.functions) body.push(ref.function(fn, '##'));

		for (const entry of classes) body.push(ref.class(entry));

		const description = ns.doc ? firstSentence(ns.doc).replace(/`/g, '') : '';

		pages.push(
			page(namespaceSlug(ns.name), ns.name, description, reference, astral.file, body),
		);
	}

	const regexBody = [prose(regex.namespaces[0]?.doc ?? ''), ''];

	for (const fn of regex.namespaces.flatMap((ns) => ns.functions))
		regexBody.push(ref.function(fn, '##'));

	for (const entry of regex.classes) regexBody.push(ref.class(entry));

	pages.push(
		page(
			'regex',
			'regex',
			'JavaScript-style patterns on a linear-time engine.',
			reference,
			regex.file,
			regexBody,
		),
	);

	for (const ns of pluto.namespaces) {
		const isGlobal = ns.name === '_G';
		const body = [prose(isGlobal ? globalsDoc : ns.doc), ''];
		body.push(...ref.fields(ns.fields, 'Value'));

		for (const fn of ns.functions) body.push(ref.function(fn, '##'));

		pages.push(
			page(
				isGlobal ? 'pluto-globals' : `pluto-${ns.name}`,
				isGlobal ? 'Global Functions' : ns.name,
				firstSentence(isGlobal ? globalsDoc : ns.doc),
				builtIn,
				pluto.file,
				body,
			),
		);
	}

	const coreTypes = astral.classes.filter((entry) => classPage(entry) === 'types');
	const typesBody = ['Shapes the API takes and returns that no one namespace owns.', ''];

	for (const entry of astral.aliases) {
		typesBody.push(
			`## \`${entry.name}\``,
			'',
			entry.doc ? `${prose(entry.doc)}\n` : '',
			'```lua',
			`---@alias ${entry.name} ${entry.type}`,
			'```',
			'',
		);
	}

	for (const entry of coreTypes) typesBody.push(ref.class(entry));

	pages.push(
		page(
			'types',
			'Core Types',
			'Aliases and classes shared across the API.',
			types,
			astral.file,
			typesBody,
			'box',
		),
	);

	const enumsBody = [
		'Enums are frozen tables: reading a member that does not exist is an error.',
		'',
	];

	for (const entry of astral.enums) {
		enumsBody.push(`## \`${entry.name}\``, '');

		if (entry.doc) {
			enumsBody.push(prose(entry.doc), '');
		}

		enumsBody.push(
			'| Member | Value |',
			'| --- | --- |',
			...entry.members.map(
				(member) => `| \`${member.key}\` | \`${member.value.replace(/\|/g, '\\|')}\` |`,
			),
			'',
		);
	}

	pages.push(
		page(
			'enums',
			'Enums',
			'Every astral enum and its values.',
			types,
			astral.file,
			enumsBody,
			'layers',
		),
	);

	const discordBody = [
		"Discord's own payloads, typed from [discord-api-spec](https://github.com/discord/discord-api-spec) with `astral sdk discord-types`.",
		'',
	];

	for (const entry of discord.aliases) {
		discordBody.push(`## \`${entry.name}\``, '');

		if (entry.variants.length) {
			discordBody.push(
				'| Value | Name |',
				'| --- | --- |',
				...entry.variants.map(
					(variant) =>
						`| \`${variant.value.replace(/\|/g, '\\|')}\` | ${cell(variant.doc)} |`,
				),
				'',
			);
		} else {
			discordBody.push('```lua', `---@alias ${entry.name} ${entry.type}`, '```', '');
		}
	}

	for (const entry of discord.classes) discordBody.push(ref.class(entry));

	pages.push(
		page(
			'discord-types',
			'Discord Types',
			"Discord's API payloads as discord.* classes.",
			types,
			discord.file,
			discordBody,
			'discord',
		),
	);

	const byPermission = new Map<string, string[]>();

	for (const [fn, permission] of permissions)
		byPermission.set(permission, [...(byPermission.get(permission) ?? []), fn]);

	const permissionsBody = [
		"A manifest lists what a plugin may use in `permissions = [...]`. A call outside that list raises an error, and the plugin's page shows the list.",
		'',
	];

	for (const [permission, fns] of [...byPermission].sort(([a], [b]) => a.localeCompare(b))) {
		permissionsBody.push(`## \`${permission}\``, '');
		const text =
			permissionText[`ASTRAL_PERMISSION_${permission.toUpperCase().replace(/\./g, '_')}`];

		if (text) {
			permissionsBody.push(prose(text), '');
		}

		permissionsBody.push(
			fns
				.map((fn) =>
					ref.functionLinks.get(fn)
						? `[\`${fn}\`](${ref.functionLinks.get(fn)})`
						: `\`${fn}\``,
				)
				.join(', '),
			'',
		);
	}

	pages.push(
		page(
			'manifest-permissions',
			'Permissions',
			'What each manifest permission unlocks.',
			types,
			'packages/sdk/permissions.toml',
			permissionsBody,
			'lock',
		),
	);

	// The handful of type pages sit above the long namespace list.
	return [
		...pages.filter((entry) => entry.group === types),
		...pages.filter((entry) => entry.group !== types),
	];
}
