import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import remarkFrontmatter from 'remark-frontmatter';
import { toString } from 'mdast-util-to-string';
import { createProcessor } from '@mdx-js/mdx';
// Finds the docs pages: the MDX under `docs/<section>` in `meta.toml` order, plus the generated SDK
// reference. Each page's headings and search text come from one parse.
import { execFile } from 'node:child_process';
import { join, relative } from 'node:path';
import type { RootContent } from 'mdast';
import { promisify } from 'node:util';
import remarkGfm from 'remark-gfm';

import { createSlugger } from './slug.ts';
import { type GeneratedPage, sdkPages } from './sdk.ts';
import { compatPage } from './compat.ts';
import { parseToml } from '../site-wasm.ts';

const run = promisify(execFile);

export const sectionKeys = ['user', 'developer', 'sdk'] as const;
export type SectionKey = (typeof sectionKeys)[number];

export type TocEntry = { id: string; title: string; depth: number };
export type SearchEntry = { page: string; id: string; heading: string; text: string };

export type SourcePage = {
	section: SectionKey;
	slug: string;
	title: string;
	description: string;
	icon?: string;
	group: string;
	groupIcon?: string;
	/** The module id the page's MDX loads from. */
	id: string;
	/** Repository-relative source, for "Edit on GitHub". */
	from: string;
	generated: boolean;
	/** The MDX without frontmatter. */
	body: string;
	toc: TocEntry[];
	search: SearchEntry[];
	updated?: string;
};

export type SectionMeta = { key: SectionKey; label: string; home: string };

type Meta = { title?: string; group?: string; icon?: string; pages?: string[] };
type Frontmatter = { data: Record<string, string>; body: string };
type Outline = { toc: TocEntry[]; search: SearchEntry[] };
type Collected = { sections: SectionMeta[]; pages: SourcePage[] };

/** The generated reference's module ids sit beside the hand-written SDK pages, under a folder that never exists. */
export const generatedDir = 'docs/sdk/__generated__';

/**
 * Reads `key: value` frontmatter; the docs only use plain strings.
 * @param source A page's MDX.
 * @returns The frontmatter and the body after it.
 */
export function frontmatter(source: string): Frontmatter {
	const match = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?/.exec(source);

	if (!match) {
		return { data: {}, body: source };
	}

	const data: Record<string, string> = {};

	for (const line of match[1].split('\n')) {
		const entry = /^(\w+):\s*(.*)$/.exec(line.trim());

		if (entry) {
			data[entry[1]] = entry[2].replace(/^(['"])(.*)\1$/, '$2');
		}
	}

	return { data, body: source.slice(match[0].length) };
}

const parser = createProcessor({ remarkPlugins: [remarkGfm, remarkFrontmatter] });

/** Block nodes whose children read as separate words; `toString` would run table cells together. */
const spaced = new Set(['table', 'tableRow', 'tableCell', 'list', 'listItem', 'mdxJsxFlowElement']);

function plainText(node: RootContent): string {
	if (!('children' in node)) {
		return toString(node);
	}

	return node.children.map((child) => plainText(child)).join(spaced.has(node.type) ? ' ' : '');
}

/**
 * Headings for "On this page" and sections for search, with the ids the compiled page gives its headings.
 * @param body A page's MDX without frontmatter.
 * @param key The page's `section/slug`.
 * @returns Its table of contents and search entries.
 */
export function outline(body: string, key: string): Outline {
	const tree = parser.parse(body);
	const slug = createSlugger();
	const toc: TocEntry[] = [];
	const search: SearchEntry[] = [{ page: key, id: '', heading: '', text: '' }];

	for (const node of tree.children) {
		if (node.type === 'heading') {
			const title = toString(node);
			const id = slug(title);

			if (node.depth === 2 || node.depth === 3) {
				toc.push({ id, title, depth: node.depth });
			}

			search.push({ page: key, id, heading: title, text: '' });
			continue;
		}

		if (node.type === 'code' || node.type === 'yaml' || node.type === 'mdxjsEsm') {
			continue;
		}

		const current = search.at(-1)!;

		// Enough to match on and show a snippet; the whole text would make the index heavy.
		if (current.text.length < 280) {
			current.text = `${current.text} ${plainText(node)}`
				.replace(/\s+/g, ' ')
				.trim()
				.slice(0, 280);
		}
	}

	return { toc, search: search.filter((entry) => entry.heading || entry.text) };
}

/**
 * `plug` → `PlugIcon`; the names the site's icon set exports.
 * @param name A kebab-case icon name.
 * @returns The export's name.
 */
export const iconExport = (name: string) =>
	`${name.replace(/(^|-)(\w)/g, (_, __, char: string) => char.toUpperCase())}Icon`;

function readIcons(web: string): Set<string> {
	const source = readFileSync(join(web, 'src/ui/icons.tsx'), 'utf8');

	return new Set([...source.matchAll(/export const (\w+Icon)\b/g)].map((match) => match[1]));
}

async function lastUpdated(repo: string, file: string): Promise<string | undefined> {
	try {
		const { stdout } = await run('git', ['log', '-1', '--format=%aI', '--', file], {
			cwd: repo,
		});

		return stdout.trim() || undefined;
	} catch {
		return undefined;
	}
}

const readMeta = (dir: string): Meta =>
	existsSync(join(dir, 'meta.toml'))
		? (parseToml(readFileSync(join(dir, 'meta.toml'), 'utf8')) as Meta)
		: {};

/** Names in `meta.toml` order, then the rest alphabetically. */
function ordered(dir: string, meta: Meta): string[] {
	const names = readdirSync(dir)
		.filter(
			(name) =>
				name.endsWith('.mdx') ||
				(statSync(join(dir, name)).isDirectory() && !name.startsWith('_')),
		)
		.map((name) => name.replace(/\.mdx$/, ''));
	const listed = (meta.pages ?? []).filter((name) => names.includes(name));

	return [...listed, ...names.filter((name) => !listed.includes(name)).sort()];
}

/**
 * Every docs page, in sidebar order, and the sections' labels.
 * @param repo The repository root.
 * @param web The web app's root.
 * @returns The sections and pages.
 */
export async function collect(repo: string, web: string): Promise<Collected> {
	const icons = readIcons(web);

	function checkIcon(icon: string | undefined, where: string): string | undefined {
		if (icon && !icons.has(iconExport(icon))) {
			throw new Error(
				`${where}: no icon "${icon}" (${iconExport(icon)}) in src/ui/icons.tsx`,
			);
		}

		return icon || undefined;
	}

	const pages: SourcePage[] = [];
	const sections: SectionMeta[] = [];
	const generatedPages = (section: string): GeneratedPage[] => {
		if (section === 'sdk') {
			return sdkPages(repo);
		}

		const compat = section === 'developer' ? compatPage(repo) : undefined;

		return compat ? [compat] : [];
	};

	for (const section of sectionKeys) {
		const root = join(repo, 'docs', section);
		const rootMeta = readMeta(root);

		function read(file: string, group: string, groupIcon?: string): void {
			const from = relative(repo, file);
			const { data, body } = frontmatter(readFileSync(file, 'utf8'));

			if (!data.title || !data.description) {
				throw new Error(`${from}: frontmatter needs a title and a description`);
			}

			const slug = file
				.split('/')
				.at(-1)!
				.replace(/\.mdx$/, '');
			const key = `${section}/${slug}`;

			pages.push({
				section,
				slug,
				title: data.title,
				description: data.description,
				icon: checkIcon(data.icon, from),
				group,
				groupIcon,
				id: file,
				from,
				generated: false,
				body,
				...outline(body, key),
			});
		}

		for (const name of ordered(root, rootMeta)) {
			const path = join(root, name);

			if (existsSync(`${path}.mdx`)) {
				read(`${path}.mdx`, rootMeta.group ?? '');
				continue;
			}

			const meta = readMeta(path);
			const group = meta.title ?? name;
			const groupIcon = checkIcon(meta.icon, relative(repo, join(path, 'meta.toml')));

			for (const child of ordered(path, meta))
				if (existsSync(join(path, `${child}.mdx`))) {
					read(join(path, `${child}.mdx`), group, groupIcon);
				}
		}

		for (const page of generatedPages(section)) {
			const key = `${section}/${page.slug}`;

			pages.push({
				section,
				slug: page.slug,
				title: page.title,
				description: page.description,
				icon: checkIcon(page.icon, page.from),
				group: page.group,
				id: join(repo, generatedDir, `${page.slug}.mdx`),
				from: page.from,
				generated: true,
				body: page.mdx,
				...outline(page.mdx, key),
			});
		}

		const own = pages.filter((page) => page.section === section);
		const slugs = new Set<string>();

		for (const page of own) {
			if (slugs.has(page.slug)) {
				throw new Error(`docs/${section}: two pages are named "${page.slug}"`);
			}

			slugs.add(page.slug);
		}

		if (own.length) {
			sections.push({ key: section, label: rootMeta.title ?? section, home: own[0].slug });
		}
	}

	const dates = new Map<string, Promise<string | undefined>>();

	for (const page of pages)
		if (!dates.has(page.from)) {
			dates.set(page.from, lastUpdated(repo, page.from));
		}

	await Promise.all(pages.map(async (page) => (page.updated = await dates.get(page.from))));

	return { sections, pages };
}
