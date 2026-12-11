import type { Plugin } from 'vite';

import { parseToml } from './site-wasm.ts';

export function astralToml(): Plugin {
	return {
		name: 'astral-toml',
		transform(code, id) {
			if (!id.endsWith('.toml')) return;

			return { code: `export default ${JSON.stringify(parseToml(code))};`, map: null };
		},
	};
}
