import type { AddonKind } from '~/addons/types';
import {
	BoxIcon,
	FontIcon,
	GridIcon,
	PaletteIcon,
	PlugIcon,
	SmileIcon,
	SparkleIcon,
	SpeakerIcon,
	type Icon,
} from '~/ui/icons';

export type KindEntry = {
	kind: AddonKind;
	label: string;
	icon: Icon;
	text: string;
	name: string;
};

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
	{
		kind: 'sound-pack',
		label: 'Sound pack',
		icon: SpeakerIcon,
		text: "Replace Discord's sounds.",
		name: 'My sounds',
	},
	{
		kind: 'shader',
		label: 'Shader',
		icon: SparkleIcon,
		text: 'Something that moves behind the chats.',
		name: 'My shader',
	},
	{
		kind: 'bundle',
		label: 'Bundle',
		icon: BoxIcon,
		text: 'A theme, a shader and packs in one.',
		name: 'My bundle',
	},
];

/**
 * @param kind The kind.
 * @returns How menus name and draw it.
 */
export function kindEntry(kind: AddonKind): KindEntry {
	return KINDS.find((entry) => entry.kind === kind) ?? KINDS[0];
}
