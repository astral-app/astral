// The apps that add astral's sources in one tap, and the links that open them with the source filled in.
import { links } from '~/site/data';

import type { StepSource } from './sideload-routes';

import obtainiumIcon from './sources/obtainium.webp';
import sidestoreIcon from './sources/sidestore.webp';
import altstoreIcon from './sources/altstore.webp';
import featherIcon from './sources/feather.webp';
import sileoIcon from './sources/sileo.webp';
import zebraIcon from './sources/zebra.webp';

/** An app that adds a source through its URL scheme. */
export type SourceApp = { name: string; icon: string; href: string };

type ObtainiumApp = { id: string; name: string; file: RegExp };

// The URL schemes match AltDirect's, the same ones Unbound's install page uses.
const feather: SourceApp = {
	name: 'Feather',
	icon: featherIcon,
	href: `feather://source/${links.altstore.daily}`,
};
const altstore: SourceApp = {
	name: 'AltStore',
	icon: altstoreIcon,
	href: `altstore-classic://source?url=${links.altstore.daily}`,
};

const sidestore: SourceApp = {
	name: 'SideStore',
	icon: sidestoreIcon,
	href: `sidestore://source?url=${links.altstore.daily}`,
};

export const appManagers: SourceApp[] = [feather, sidestore, altstore];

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

function obtainiumApp(name: string, app: ObtainiumApp): SourceApp {
	return { name, icon: obtainiumIcon, href: obtainiumLink(app) };
}

// The patched app replaces Discord, so Obtainium tracks both builds under Discord's package id.
export const obtainium = {
	app: obtainiumApp('Obtainium', {
		id: 'com.discord',
		name: 'astral',
		file: /^astral\.apks$/,
	}),
	slim: obtainiumApp('Obtainium, slim', {
		id: 'com.discord',
		name: 'astral',
		file: /^astral-slim\.apks$/,
	}),
	module: obtainiumApp('Obtainium', {
		id: 'app.astral.android',
		name: 'astral module',
		file: /^astral-module\.apk$/,
	}),
};

export const sourceApps: Record<StepSource, SourceApp> = {
	altstore,
	feather,
	sidestore,
	obtainium: obtainium.app,
	'obtainium-module': obtainium.module,
};
