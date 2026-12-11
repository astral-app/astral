// Writes the Discord compatibility page from the scans the Discord compatibility workflow records in `docs/compat`.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import type { GeneratedPage } from './sdk.ts';
import { parseToml } from '../site-wasm.ts';

type Scan = {
	channel?: string;
	version?: string;
	versionCode?: number;
	build?: string;
	phoenix?: boolean;
	supported?: boolean;
	phoenixUUID?: string;
	probe?: { resolved?: number; missing?: string; properties?: Record<string, number> };
	patterns?: Record<string, number>;
	propertiesFound?: number;
	propertiesExpected?: number;
	missingProperties?: string[];
	missingHookAnchors?: string[];
	methods?: Record<string, boolean>;
	events?: Record<string, boolean>;
	optionalNetworkHooks?: Record<string, boolean>;
};

export type CompatScan = { platform: 'ios' | 'android'; channel: string; scan: Scan };

const folder = 'docs/compat';
const yes = (value: boolean | undefined) => (value ? 'yes' : 'no');

/**
 * Every recorded scan, iOS first, then by channel from stable to alpha.
 * @param repo The repository root.
 * @returns The scans.
 */
export function compatScans(repo: string): CompatScan[] {
	const root = join(repo, folder);

	if (!existsSync(root)) {
		return [];
	}

	const order = ['stable', 'beta', 'alpha'];

	return readdirSync(root)
		.filter((name) => /^(ios|android)-\w+\.toml$/.test(name))
		.map((name) => {
			const [platform, channel] = name.replace(/\.toml$/, '').split('-') as [
				CompatScan['platform'],
				string,
			];

			return {
				platform,
				channel,
				scan: parseToml(readFileSync(join(root, name), 'utf8')) as Scan,
			};
		})
		.sort(
			(a, b) =>
				a.platform.localeCompare(b.platform) * -1 ||
				order.indexOf(a.channel) - order.indexOf(b.channel),
		);
}

function build(entry: CompatScan): string {
	const { scan } = entry;

	return entry.platform === 'ios'
		? `${scan.version ?? '?'} (${scan.build ?? '?'})`
		: String(scan.versionCode ?? '?');
}

function checks(table: Record<string, boolean> | undefined): string[] {
	return Object.entries(table ?? {}).map(
		([name, found]) => `| ${name} | ${found ? 'found' : 'missing'} |`,
	);
}

function patternText(count: number): string {
	if (count === 1) {
		return 'unique';
	}

	return count === 0 ? 'no match (located another way)' : `${count} matches`;
}

function section(entry: CompatScan): string[] {
	const { scan } = entry;
	const title = `${entry.platform === 'ios' ? 'iOS' : 'Android'} ${entry.channel}`;
	const lines = [`## ${title}`, ''];

	lines.push(
		`Discord ${build(entry)}: Phoenix ${yes(scan.phoenix)}, supported ${yes(scan.supported)}.`,
		'',
	);

	if (entry.platform === 'ios') {
		const properties = Object.keys(scan.probe?.properties ?? {});
		lines.push(
			`${scan.probe?.resolved ?? properties.length} wire properties resolved in Phoenix build \`${scan.phoenixUUID ?? '?'}\`.`,
			'',
			'| Byte pattern | Matches |',
			'| --- | --- |',
			...Object.entries(scan.patterns ?? {}).map(
				([name, count]) => `| ${name} | ${patternText(count)} |`,
			),
			'',
		);

		if (properties.length) {
			lines.push(
				'<Accordions>',
				"\t<Accordion title='Resolved wire properties'>",
				'',
				properties.map((name) => `\`${name}\``).join(', '),
				'',
				'\t</Accordion>',
				'</Accordions>',
				'',
			);
		}

		return lines;
	}

	lines.push(
		`${scan.propertiesFound ?? 0} of ${scan.propertiesExpected ?? 0} wire properties found.`,
		'',
		'| Hook | Status |',
		'| --- | --- |',
		...checks(scan.methods),
		...checks(scan.events),
		...checks(scan.optionalNetworkHooks),
		'',
	);

	for (const [label, missing] of [
		['Missing properties', scan.missingProperties],
		['Missing hook anchors', scan.missingHookAnchors],
	] as const)
		if (missing?.length) {
			lines.push(`${label}: ${missing.map((name) => `\`${name}\``).join(', ')}.`, '');
		}

	return lines;
}

/**
 * The Discord compatibility page, or nothing before the first recorded scan.
 * @param repo The repository root.
 * @returns The page.
 */
export function compatPage(repo: string): GeneratedPage | undefined {
	const scans = compatScans(repo);

	if (!scans.length) {
		return undefined;
	}

	const mdx = [
		'Where astral finds its hooks in each Discord build it supports. The Discord compatibility workflow scans every channel every six hours and records the results here; alpha is an early warning and is not fixed.',
		'',
		'| Platform | Channel | Discord | Supported |',
		'| --- | --- | --- | --- |',
		...scans.map(
			(entry) =>
				`| ${entry.platform === 'ios' ? 'iOS' : 'Android'} | ${entry.channel} | ${build(entry)} | ${yes(entry.scan.supported)} |`,
		),
		'',
		...scans.flatMap(section),
	].join('\n');

	return {
		slug: 'discord-compatibility',
		title: 'Discord Compatibility',
		description: 'The hooks astral found in each Discord build, per platform and channel.',
		icon: 'link',
		group: 'Plugins',
		from: folder,
		mdx,
	};
}

export type CompatStatus = {
	platform: CompatScan['platform'];
	channel: string;
	build: string;
	supported: boolean;
	missingProperties: string[];
	missingHooks: string[];
};

/**
 * What the studio needs from each recorded scan: whether the build is supported and what astral could not find.
 * @param repo The repository root.
 * @returns One status per platform and channel.
 */
export function compatStatus(repo: string): CompatStatus[] {
	return compatScans(repo).map((entry) => {
		const { scan } = entry;
		const hooks = { ...scan.methods, ...scan.events, ...scan.optionalNetworkHooks };
		const missingHooks = [
			...Object.entries(hooks)
				.filter(([, found]) => !found)
				.map(([name]) => name),
			...(scan.missingHookAnchors ?? []),
		];
		const missingProperties =
			entry.platform === 'ios'
				? (scan.probe?.missing ?? '').split(/[\s,]+/).filter(Boolean)
				: (scan.missingProperties ?? []);

		return {
			platform: entry.platform,
			channel: entry.channel,
			build: build(entry),
			supported: scan.supported === true,
			missingProperties,
			missingHooks,
		};
	});
}
