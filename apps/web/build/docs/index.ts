// Serves the docs as virtual modules and each page as a Solid module; the client build also
// writes `llms.txt`, `llms-full.txt` and every page as Markdown.
import { join, resolve } from 'node:path';
import type { Plugin } from 'vite';

import { type SectionMeta, type SourcePage, collect, generatedDir } from './source.ts';
import { compileDoc } from './mdx.ts';
import { sdkFunctionLinks } from './sdk.ts';
import { compatStatus } from './compat.ts';
import { compressedSize } from '../precompress.ts';
import { studioOutput } from '../studio-output.ts';

const repo = resolve(import.meta.dirname, '../../../..');
const web = resolve(import.meta.dirname, '../..');
const github = 'https://github.com/astral-app/astral';
const origin = 'https://astral.llc';
const mainId = 'virtual:astral-docs';
const searchId = 'virtual:astral-docs/search';
const linksId = 'virtual:astral-docs/sdk-links';
const compatId = 'virtual:astral-docs/compat';
const engineId = 'virtual:astral-docs/engine';
const generatedRoot = join(repo, generatedDir);

type Docs = { sections: SectionMeta[]; pages: SourcePage[] };

const pagePath = (page: SourcePage) => `/docs/${page.section}/${page.slug}`;

/** A page as Markdown: its title and description, then the body as written. */
const markdown = (page: SourcePage) =>
	`# ${page.title}\n\n${page.description ? `> ${page.description}\n\n` : ''}${page.body.trim()}\n`;

/**
 * The vite plugin that turns `docs/` into the site's docs pages.
 * @returns The plugin.
 */
export function astralDocs(): Plugin {
	let cache: Promise<Docs> | undefined;
	let building = false;
	const docs = () => (cache ??= collect(repo, web));

	return {
		name: 'astral-docs',
		enforce: 'pre',
		configResolved({ command }) {
			building = command === 'build';
		},
		resolveId(id) {
			if (
				id === mainId ||
				id === searchId ||
				id === linksId ||
				id === compatId ||
				id === engineId
			) {
				return `\0${id}`;
			}

			// The generated reference has no file; its id only has to end in `.mdx` for Solid's compiler to take it.
			if (id.startsWith(generatedRoot)) {
				return id;
			}
		},
		async load(id) {
			if (id === `\0${compatId}`) {
				return `export const compat = ${JSON.stringify(compatStatus(repo))};`;
			}

			if (id === `\0${engineId}`) {
				const size = building
					? await compressedSize(
							studioOutput('preview.wasm', 'studio', 'build', '--preview'),
						)
					: undefined;

				return `export const engineDownload = ${JSON.stringify(size)};`;
			}

			if (id === `\0${linksId}`) {
				this.addWatchFile(join(repo, 'packages/sdk/library/astral.lua'));

				return `export const sdkLinks = ${JSON.stringify(sdkFunctionLinks(repo))};`;
			}

			if (id === `\0${mainId}`) {
				const { sections, pages } = await docs();

				for (const page of pages)
					if (!page.generated) {
						this.addWatchFile(page.id);
					}

				const meta = pages.map((page) => ({
					section: page.section,
					slug: page.slug,
					title: page.title,
					description: page.description,
					icon: page.icon,
					group: page.group,
					groupIcon: page.groupIcon,
					toc: page.toc,
					updated: page.updated,
					edit: page.generated
						? `${github}/blob/main/${page.from}`
						: `${github}/edit/main/${page.from}`,
					generated: page.generated,
				}));
				const loaders = pages.map(
					(page) =>
						`\t${JSON.stringify(`${page.section}/${page.slug}`)}: () => import(${JSON.stringify(page.id)}),`,
				);

				return [
					`export const sections = ${JSON.stringify(sections)};`,
					`export const pages = ${JSON.stringify(meta)};`,
					`export const loaders = {\n${loaders.join('\n')}\n};`,
				].join('\n');
			}

			if (id === `\0${searchId}`) {
				const { pages } = await docs();

				return `export default ${JSON.stringify(pages.flatMap((page) => page.search))};`;
			}

			if (!id.startsWith(generatedRoot)) return;

			const slug = id.slice(generatedRoot.length + 1, -'.mdx'.length);
			const page = (await docs()).pages.find(
				(entry) => entry.generated && entry.slug === slug,
			);

			return page?.body;
		},
		async transform(code, id) {
			if (!id.endsWith('.mdx')) return;

			return { code: compileDoc(code, id), map: null };
		},
		handleHotUpdate({ file }) {
			// A changed page or meta.toml rebuilds the page list on the next request.
			if (
				file.startsWith(join(repo, 'docs')) ||
				file.startsWith(join(repo, 'packages/sdk'))
			) {
				cache = undefined;
			}
		},
		async generateBundle() {
			if (this.environment?.name !== 'client') return;

			const { sections, pages } = await docs();
			const index = sections.map((section) => {
				const lines = pages
					.filter((page) => page.section === section.key)
					.map(
						(page) =>
							`- [${page.title}](${origin}${pagePath(page)}.md)${page.description ? `: ${page.description}` : ''}`,
					);

				return `## ${section.label}\n\n${lines.join('\n')}`;
			});
			const intro =
				'# astral\n\n> A client mod for the Discord app on iPhone, iPad and Android, with Lua plugins, themes and packs.\n';

			this.emitFile({
				type: 'asset',
				fileName: 'llms.txt',
				source: `${intro}\n${index.join('\n\n')}\n`,
			});
			this.emitFile({
				type: 'asset',
				fileName: 'llms-full.txt',
				source: pages.map(markdown).join('\n\n'),
			});

			for (const page of pages)
				this.emitFile({
					type: 'asset',
					fileName: `${pagePath(page).slice(1)}.md`,
					source: markdown(page),
				});
		},
	};
}
