import type { AddonKind } from '~/addons/types';
import { FontIcon, GridIcon, PaletteIcon, PlugIcon, SmileIcon, type Icon } from '~/ui/icons';

export type KindEntry = {
	kind: AddonKind;
	label: string;
	icon: Icon;
	/** One line on what it makes. */
	text: string;
	/** The name a new one starts with. */
	name: string;
};

/** The kinds of addon a project holds, in the order every menu lists them. */
export const KINDS: KindEntry[] = [
	{
		kind: 'plugin',
		label: 'Plugin',
		icon: PlugIcon,
		text: 'Change how Discord behaves.',
		name: 'My plugin',
	},
	{
		kind: 'theme',
		label: 'Theme',
		icon: PaletteIcon,
		text: 'Recolour Discord.',
		name: 'My theme',
	},
	{
		kind: 'icon-pack',
		label: 'Icon pack',
		icon: GridIcon,
		text: "Replace Discord's icons.",
		name: 'My icons',
	},
	{
		kind: 'font-pack',
		label: 'Font pack',
		icon: FontIcon,
		text: "Replace Discord's fonts.",
		name: 'My font',
	},
	{
		kind: 'emoji-pack',
		label: 'Emoji pack',
		icon: SmileIcon,
		text: "Replace Discord's emoji.",
		name: 'My emoji',
	},
];

/**
 * @param kind The kind.
 * @returns How menus name and draw it.
 */
export function kindEntry(kind: AddonKind): KindEntry {
	return KINDS.find((entry) => entry.kind === kind) ?? KINDS[0];
}
