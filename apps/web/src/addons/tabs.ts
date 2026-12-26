import type { AddonKind } from './types';

export type ListingTab = 'plugins' | 'themes' | 'shaders' | 'packs' | 'bundles';

export type Tab = {
	key: ListingTab;
	path: `/addons/${ListingTab}`;
	label: string;
	title: string;
	lede: string;
	kinds: AddonKind[];
};

export const tabs: Tab[] = [
	{
		key: 'plugins',
		path: '/addons/plugins',
		label: 'Plugins',
		title: 'Plugins',
		lede: 'Signed, sandboxed Lua that changes how Discord works.',
		kinds: ['plugin'],
	},
	{
		key: 'themes',
		path: '/addons/themes',
		label: 'Themes',
		title: 'Themes',
		lede: 'Recolour Discord, top to bottom.',
		kinds: ['theme'],
	},
	{
		key: 'shaders',
		path: '/addons/shaders',
		label: 'Shaders',
		title: 'Shaders',
		lede: 'Moving backgrounds behind your chats, over any theme.',
		kinds: ['shader'],
	},
	{
		key: 'packs',
		path: '/addons/packs',
		label: 'Packs',
		title: 'Icon, emoji, font and sound packs',
		lede: 'New icons, emoji, fonts and sounds in one go.',
		kinds: ['icon-pack', 'emoji-pack', 'font-pack', 'sound-pack'],
	},
	{
		key: 'bundles',
		path: '/addons/bundles',
		label: 'Bundles',
		title: 'Bundles',
		lede: 'A theme, a shader and packs that belong together, applied in one tap.',
		kinds: ['bundle'],
	},
];

export const kindLabel: Record<AddonKind, string> = {
	plugin: 'Plugin',
	theme: 'Theme',
	'icon-pack': 'Icon pack',
	'emoji-pack': 'Emoji pack',
	'font-pack': 'Font pack',
	'sound-pack': 'Sound pack',
	shader: 'Shader',
	bundle: 'Bundle',
};

/**
 * The listing tab an addon kind is shown under.
 * @param kind The addon's kind.
 * @returns The tab holding that kind.
 */
export const tabOf = (kind: AddonKind) => tabs.find((tab) => tab.kinds.includes(kind))!;
