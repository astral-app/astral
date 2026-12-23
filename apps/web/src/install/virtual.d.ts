declare module 'virtual:astral-release' {
	import type { Release } from '~/install/release';

	export const release: Release | null;
}

declare module 'virtual:astral-sideload-tools' {
	import type { ToolVersions } from '~/install/sideload-routes';

	export const sideloadTools: ToolVersions;
}
