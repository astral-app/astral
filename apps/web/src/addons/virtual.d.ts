declare module 'virtual:astral-addons' {
	import type { Addon } from './types';

	export const addons: Addon[];
}

declare module 'virtual:astral-addons/count' {
	export const pluginCount: number;
}

declare module 'virtual:astral-addons/remix' {
	import type { AddonKind, Author } from './types';

	type RemixText = {
		kind: 'plugin' | 'theme';
		name: string;
		authors: Author[];
		source: string;
		modules?: Record<string, string>;
		/** A plugin's manifest.toml. */
		manifest?: Record<string, unknown>;
		/** A plugin's pictures and sounds, which the catalog serves under `base`. */
		files?: string[];
		base?: string;
	};
	type RemixPack = { kind: AddonKind; name: string; base: string; files: string[] };
	type Remix = RemixText | RemixPack;

	export const listed: { id: string; kind: AddonKind; name: string; description?: string }[];

	export const remixes: Record<string, () => Promise<{ remix: Remix }>>;
}

declare module 'virtual:astral-addons/listing-wasm' {
	export const listingWasm: string;
}
