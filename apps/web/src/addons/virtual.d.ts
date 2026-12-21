declare module 'virtual:astral-addons' {
	import type { Addon } from './types';

	export const addons: Addon[];
}

declare module 'virtual:astral-addons/count' {
	export const pluginCount: number;
}

declare module 'virtual:astral-addons/remix' {
	import type { Author } from './types';

	export const remixes: Record<string, { name: string; authors: Author[]; source: string }>;
}

declare module 'virtual:astral-addons/listing-wasm' {
	export const listingWasm: string;
}
