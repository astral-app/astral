import { parse } from 'smol-toml';
import type { Plugin } from 'vite';

export function astralToml(): Plugin {
	return {
		name: 'astral-toml',
		transform(code, id) {
			if (!id.endsWith('.toml')) return;

			return { code: `export default ${JSON.stringify(parse(code))};`, map: null };
		},
	};
}
