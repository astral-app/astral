import { expect, test } from 'bun:test';
import type { Rolldown } from 'vite';

import { studioFiles } from '../../../build/studio-files';

type ChunkParts = {
	isEntry?: boolean;
	moduleIds?: string[];
	imports?: string[];
	assets?: string[];
};

function chunk(fileName: string, { assets = [], ...parts }: ChunkParts) {
	return {
		type: 'chunk',
		fileName,
		isEntry: false,
		moduleIds: [],
		imports: [],
		viteMetadata: { importedAssets: new Set(assets), importedCss: new Set() },
		...parts,
	};
}

test('the first visit keeps what the studio imports, and the rest waits', () => {
	const files = [
		chunk('assets/index-1.js', { isEntry: true }),
		chunk('assets/app-1.js', {
			moduleIds: ['/repo/apps/web/src/studio/app.tsx?split'],
			imports: ['assets/shared-1.js'],
		}),
		chunk('assets/shared-1.js', {
			assets: ['assets/preview-1.wasm', 'assets/flow-1.bin', 'assets/sheets-1.bin'],
		}),
		chunk('assets/co-edit-1.js', {}),
		{ type: 'asset', fileName: 'assets/preview-1.wasm' },
		{ type: 'asset', fileName: 'assets/preview-1.wasm.br' },
		{ type: 'asset', fileName: 'assets/flow-1.bin' },
		{ type: 'asset', fileName: 'assets/sheets-1.bin' },
		{ type: 'asset', fileName: 'og/card.png' },
	];
	const bundle = Object.fromEntries(
		files.map((file) => [file.fileName, file]),
	) as unknown as Rolldown.OutputBundle;

	expect(studioFiles(bundle, ['/icon.svg'], ['/discord-strings/fr.bin'])).toEqual({
		core: [
			'/icon.svg',
			'/assets/index-1.js',
			'/assets/app-1.js',
			'/assets/shared-1.js',
			'/assets/preview-1.wasm',
			'/assets/flow-1.bin',
		],
		extra: ['/assets/co-edit-1.js', '/assets/sheets-1.bin', '/discord-strings/fr.bin'],
	});
});
