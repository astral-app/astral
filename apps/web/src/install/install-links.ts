// The apps that add astral's sources in one tap, and the links that open them with the source filled in.
import { links } from '~/site/data';

import obtainiumIcon from './sources/obtainium.webp';
import sidestoreIcon from './sources/sidestore.webp';
import altstoreIcon from './sources/altstore.webp';
import featherIcon from './sources/feather.webp';
import ryukSignIcon from './sources/ryuksign.webp';
import sileoIcon from './sources/sileo.webp';
import zebraIcon from './sources/zebra.webp';

/** An app that adds a source through its URL scheme. */
export type SourceApp = { name: string; icon: string; href: string };

type ObtainiumApp = { id: string; name: string; file: RegExp };

// The URL schemes match AltDirect's, the same ones Unbound's install page uses.
export const appManagers: SourceApp[] = [
	{ name: 'Feather', icon: featherIcon, href: `feather://source/${links.altstore}` },
	// RyukSign handles sources through Feather's scheme; ryuksign:// only handles premium keys.
	{ name: 'RyukSign', icon: ryukSignIcon, href: `feather://source/${links.altstore}` },
	{ name: 'SideStore', icon: sidestoreIcon, href: `sidestore://source?url=${links.altstore}` },
	{
		name: 'AltStore',
		icon: altstoreIcon,
		href: `altstore-classic://source?url=${links.altstore}`,
	},
];

export const packageManagers: SourceApp[] = [
	{ name: 'Sileo', icon: sileoIcon, href: `sileo://source/${links.apt}` },
	{ name: 'Zebra', icon: zebraIcon, href: `zbra://sources/add/${links.apt}` },
];

/**
 * An `obtainium://` link that adds an app tracking astral's GitHub releases. Every release is a beta,
 * so it follows prereleases too; the regex picks the one file of each release that installs.
 * @param app The installed app's package id, its name in Obtainium and the release file to fetch.
 * @returns The link.
 */
function obtainiumLink(app: ObtainiumApp): string {
	const settings = {
		apkFilterRegEx: app.file.source,
		includePrereleases: true,
		fallbackToOlderReleases: true,
		sortMethodChoice: 'date',
	};
	const config = {
		id: app.id,
		url: links.github,
		author: 'astral',
		name: app.name,
		additionalSettings: JSON.stringify(settings),
	};

	return `obtainium://app/${encodeURIComponent(JSON.stringify(config))}`;
}

export const obtainium = {
	icon: obtainiumIcon,
	// The patched app replaces Discord, so Obtainium tracks it under Discord's package id.
	app: obtainiumLink({ id: 'com.discord', name: 'astral', file: /^astral\.apks$/ }),
	module: obtainiumLink({
		id: 'app.astral.android',
		name: 'astral module',
		file: /^astral-module\.apk$/,
	}),
};
