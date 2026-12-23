import type { Rolldown } from 'vite';

/** The files the studio's service worker keeps: `core` on the first visit, `extra` once used or asked for. */
export type StudioFiles = { core: string[]; extra: string[] };

const STUDIO_PAGES = [
	'/src/studio/app.tsx',
	'/src/studio/phone-app.tsx',
	'/src/routes/studio.tsx',
	'/src/routes/studio_.phone.tsx',
];
const NEEDED_ASSET =
	/\.(?:css|js|lua|svg|toml)$|\/(?:discord-icons|flow|painter_bg|pluto|preview)-[^/]*$/;
const ASSETS = 'assets/';
const SKIPPED_EXTENSIONS = ['.br', '.map'];

function opensStudio(chunk: Rolldown.OutputChunk): boolean {
	return (
		chunk.isEntry ||
		chunk.moduleIds.some((id) => STUDIO_PAGES.some((page) => id.split('?')[0]?.endsWith(page)))
	);
}

function neededToRun(bundle: Rolldown.OutputBundle): Set<string> {
	const needed = new Set<string>();
	const queue = Object.values(bundle).filter(
		(file): file is Rolldown.OutputChunk => file.type === 'chunk' && opensStudio(file),
	);

	for (const chunk of queue) {
		if (needed.has(chunk.fileName)) {
			continue;
		}

		needed.add(chunk.fileName);

		const { importedAssets = [], importedCss = [] } = chunk.viteMetadata ?? {};

		for (const asset of [...importedCss, ...importedAssets]) {
			if (NEEDED_ASSET.test(asset)) {
				needed.add(asset);
			}
		}

		for (const name of chunk.imports) {
			const imported = bundle[name];

			if (imported?.type === 'chunk') {
				queue.push(imported);
			}
		}
	}

	return needed;
}

/**
 * Splits a build's files into what opening the studio needs and what single features load.
 * @param bundle The client build.
 * @param required The URLs outside the build every studio page asks for.
 * @param optional The URLs outside the build that single features ask for.
 * @returns The files, as URLs.
 */
export function studioFiles(
	bundle: Rolldown.OutputBundle,
	required: string[],
	optional: string[],
): StudioFiles {
	const needed = neededToRun(bundle);
	const core = [...required, ...[...needed].map((name) => `/${name}`)];
	const others = Object.keys(bundle)
		.filter(
			(name) =>
				name.startsWith(ASSETS) &&
				!needed.has(name) &&
				!SKIPPED_EXTENSIONS.some((extension) => name.endsWith(extension)),
		)
		.map((name) => `/${name}`);

	return { core, extra: [...others, ...optional] };
}
