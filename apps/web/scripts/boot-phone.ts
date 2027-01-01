import { join } from 'node:path';

import { Directory, File, type Inode } from '@bjorn3/browser_wasi_shim';

import { loadFaces } from '../src/studio/engine/discord-faces';
import { createPluto } from '../src/studio/engine/pluto';

const REPOSITORY = join(import.meta.dirname, '../../..');
const PLUGIN = 'packages/addons/plugins/clear-urls';
const LETTER_WIDTH = 8;

const engineFile = Bun.argv[2] ?? join(REPOSITORY, 'target/studio/preview.wasm');
const encoder = new TextEncoder();

function folder(entries: Record<string, Inode>): Directory {
	return new Directory(new Map(Object.entries(entries)));
}

async function bytesOf(path: string): Promise<Uint8Array> {
	return new Uint8Array(await Bun.file(join(REPOSITORY, path)).arrayBuffer());
}

const plugin = folder({
	'manifest.toml': new File(await bytesOf(`${PLUGIN}/manifest.toml`)),
	'main.lua': new File(await bytesOf(`${PLUGIN}/main.lua`)),
});
const root = folder({
	phone: folder({
		'settings.toml': new File(encoder.encode('[astral]\ndeveloper-mode = true\n')),
		plugins: folder({ 'astral.clear-urls': plugin }),
	}),
});
const version = (await Bun.file(join(REPOSITORY, 'version.txt')).text()).trim();
const engine = await createPluto(
	await WebAssembly.compile(await Bun.file(engineFile).arrayBuffer()),
	(line) => console.log(line),
	root,
	(question) => {
		const asked = question as { kind: string; text?: string };

		return asked.kind === 'measure_text' ? (asked.text ?? '').length * LETTER_WIDTH : null;
	},
	undefined,
	loadFaces((file) => bytesOf(`apps/web/public/discord-fonts/${file}`)),
);

engine.tool('phone_start', { root: '/phone', version, now_ms: Date.now() });
engine.loadScreen('flow', await bytesOf('apps/web/screens/flow.bin'));
engine.tool('phone_style', { theme: 'dark', shader: '', emoji: 'twemoji' });
engine.tool('phone_boot', null);
console.log('The simulated phone boots in the browser engine.');
