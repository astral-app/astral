import { links } from '~/site/data';

// Every package astral ships and the sources that keep it updated, as the installation guide lists them.
import type { FileKind } from './release';

import { type SourceApp, appManagers, obtainium, packageManagers } from './install-links';

// The buttons a package offers: what each downloads and its label.
export type Download = { kind: FileKind; label: string };
export type Package = {
	title: string;
	tag: string;
	file: string;
	detail: string;
	downloads: Download[];
	/** Apps that add a source for this package and keep it updated: a menu for several, a button for one. */
	managers?: Managers;
};
export type Managers = { label: string; apps: SourceApp[] };
export type Source = { label: string; value: string; detail: string };
export type Platform = {
	os: 'ios' | 'android';
	name: string;
	detail: string;
	packages: Package[];
	sources: Source[];
};

export const installPlatforms: Platform[] = [
	{
		os: 'ios',
		name: 'iOS',
		detail: 'iPhone and iPad',
		packages: [
			{
				title: 'Sideloaded',
				tag: 'No jailbreak',
				file: 'Sideload IPA',
				detail: 'Installs next to stock Discord when your signer gives it an ID of its own. Slim leaves out the classic app and is smaller.',
				downloads: [
					{ kind: 'ipa', label: 'IPA' },
					{ kind: 'ipa-slim', label: 'Slim IPA' },
				],
				managers: { label: 'App Manager', apps: appManagers },
			},
			{
				title: 'Jailbroken',
				tag: '.deb',
				file: 'iphoneos-arm64 · iphoneos-arm64e',
				detail: 'rootless (arm64) or roothide (arm64e).',
				downloads: [
					{ kind: 'deb', label: 'Rootless' },
					{ kind: 'deb-roothide', label: 'Roothide' },
				],
				managers: { label: 'Package Manager', apps: packageManagers },
			},
		],
		sources: [
			{
				label: 'AltStore source, daily',
				value: links.altstore.daily,
				detail: 'The last beta of each day, and the last five to go back to.',
			},
			{
				label: 'AltStore source, daily and slim',
				value: links.altstore.dailySlim,
				detail: 'The same without the classic app.',
			},
			{
				label: 'AltStore source, every beta',
				value: links.altstore.every,
				detail: 'Every release as it comes out, often several a day.',
			},
			{
				label: 'AltStore source, every beta and slim',
				value: links.altstore.everySlim,
				detail: 'The same without the classic app.',
			},
			{
				label: 'APT repo',
				value: links.apt,
				detail: 'Add it to your jailbroken package manager.',
			},
		],
	},
	{
		os: 'android',
		name: 'Android',
		detail: 'Phones and tablets',
		packages: [
			{
				title: 'Without root',
				tag: 'No root',
				file: 'astral.apks',
				detail: 'The patched Discord app, astral built in. Slim leaves out the classic app and is smaller.',
				downloads: [
					{ kind: 'apks', label: 'APKS' },
					{ kind: 'apks-slim', label: 'Slim APKS' },
				],
				managers: {
					label: 'Obtainium',
					apps: [obtainium.app, obtainium.slim],
				},
			},
			{
				title: 'With Xposed',
				tag: 'Module',
				file: 'astral-module.apk',
				detail: 'Scope it to Discord in Vector.',
				downloads: [{ kind: 'module', label: 'Module' }],
				managers: {
					label: 'Obtainium',
					apps: [obtainium.module],
				},
			},
		],
		sources: [],
	},
];
