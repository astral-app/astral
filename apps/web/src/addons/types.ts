// The shape of `virtual:astral-addons`, built by build/addons.ts from the catalog and git history.
export type AddonKind =
	| 'plugin'
	| 'theme'
	| 'icon-pack'
	| 'emoji-pack'
	| 'font-pack'
	| 'sound-pack'
	| 'shader'
	| 'bundle';

export type Change = {
	type: 'added' | 'fixed' | 'improved' | 'changed';
	text: string;
	sha: string;
	pr?: number;
};

export type Release = { version: string; date: string; sha: string; changes: Change[] };

export type Author = { name: string; id: string };

export type PackSound = {
	name: string;
	src: string;
	moment?: string | null;
	lengthMs?: number;
	levels?: number[];
};

export type Addon = {
	id: string;
	kind: AddonKind;
	name: string;
	description: string;
	version: string;
	/** The lowest astral API the addon runs on, when it needs more than the first. */
	minApi?: string;
	authors: Author[];
	/** Icon image URL; plugins only. */
	icon?: string;
	platforms: string[];
	/** Bytes astral downloads to install it. */
	size: number;
	source: string;
	/** Whether the studio can open a copy of it as a new project. */
	remixable?: boolean;
	/** ISO date of the newest release, when git history is available. */
	updated?: string;
	/** ISO date of its first release. */
	created?: string;
	releases: Release[];
	permissions: { key: string; text: string }[];
	settings: { type: string; title: string; subtitle?: string }[];
	/** The addons a bundle holds, as `kind.id`. */
	includes?: string[];
	/** The kinds of addon a bundle holds. */
	parts?: Exclude<AddonKind, 'plugin' | 'bundle'>[];
	theme?: {
		accent: string;
		gradient?: string[];
		swatches: string[];
		radiusScale?: number;
		fontScale?: number;
	};
	iconPack?: { count: number; icons: { name: string; src: string }[] };
	emojiPack?: { count: number; animatedCount: number; samples: string[] };
	fontPack?: { faces: [string, string][]; sample?: { name: string; src?: string | null } };
	/** The whole WGSL shader and the numbers it reads. */
	shader?: { source: string; inputs: number[]; opacity: number };
	soundPack?: { sounds: PackSound[] };
};
