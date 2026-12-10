import { describe, expect, test } from 'bun:test';

import {
	type JsonValue,
	SYNC_MAX_INSTALLS,
	normalizeInstallUrl,
	stripSyncDocument,
} from '~/server/sync';
import { avatarUrl } from '~/server/discord-sign-in';
import { ApiError } from '~/server/api';

const install = (id: string, url: string) => ({ id, url, enabled: true });

describe('stripSyncDocument', () => {
	test('install URLs lose credentials and fragments', () => {
		expect(normalizeInstallUrl('https://user:pass@astral.llc/p/manifest.toml#top')).toBe(
			'https://astral.llc/p/manifest.toml',
		);
		expect(normalizeInstallUrl('file:///etc/passwd')).toBeUndefined();
		expect(normalizeInstallUrl('not a url')).toBeUndefined();
	});

	test('bad installs are dropped and the last duplicate wins', () => {
		const stripped = stripSyncDocument({
			addons: {
				plugins: {
					installs: [
						install('astral.a', 'https://astral.llc/a1'),
						install('bad id!', 'https://astral.llc/x'),
						install('astral.b', 'ftp://astral.llc/b'),
						install('astral.a', 'https://astral.llc/a2'),
					],
				},
			},
		});

		expect(stripped.addons.plugins.installs).toEqual([
			install('astral.a', 'https://astral.llc/a2'),
		]);
	});

	test('applied must name a synced install, and plugins have none', () => {
		const stripped = stripSyncDocument({
			addons: {
				themes: { installs: [install('t', 'https://astral.llc/t')], applied: 't' },
				'icon-packs': { installs: [], applied: 'missing' },
				plugins: { installs: [install('p', 'https://astral.llc/p')], applied: 'p' },
			},
		});

		expect(stripped.addons.themes.applied).toBe('t');
		expect(stripped.addons['icon-packs'].applied).toBeNull();
		expect(stripped.addons.plugins.applied).toBeNull();
	});

	test('only the core store and synced addon stores are kept, without device-local keys', () => {
		const stripped = stripSyncDocument({
			addons: { plugins: { installs: [install('astral.a', 'https://astral.llc/a')] } },
			settings: {
				astral: { language: 'de', 'safe-mode': true, 'developer-mode': true },
				'astral.a': { on: true },
				'astral.unknown': { on: true },
				'astral::cache': { x: 1 },
				plugins: { x: 1 },
			},
		});

		expect(stripped.settings).toEqual({ astral: { language: 'de' }, 'astral.a': { on: true } });
	});

	test('values nested too deep are dropped', () => {
		let deep: JsonValue = 1;

		for (let level = 0; level < 10; level++) deep = { n: deep };

		expect(stripSyncDocument({ settings: { astral: { deep, shallow: 1 } } }).settings).toEqual({
			astral: { shallow: 1 },
		});
	});

	test('too many installs are refused, not cut', () => {
		const installs = Array.from({ length: SYNC_MAX_INSTALLS + 1 }, (_, index) =>
			install(`p${index}`, 'https://astral.llc/p'),
		);

		expect(() => stripSyncDocument({ addons: { plugins: { installs } } })).toThrow(ApiError);
	});

	test('every kind is present after stripping', () => {
		expect(Object.keys(stripSyncDocument({}).addons)).toHaveLength(5);
	});
});

describe('avatarUrl', () => {
	const user = { id: '224617799434108928', username: 'adrian' };

	test('uses the CDN, and animated avatars are gifs', () => {
		expect(avatarUrl({ ...user, avatar: 'abc' })).toEndWith('/224617799434108928/abc.png');
		expect(avatarUrl({ ...user, avatar: 'a_abc' })).toEndWith('/a_abc.gif');
	});

	test('falls back to the default avatar Discord shows', () => {
		expect(avatarUrl({ ...user, discriminator: '1337' })).toEndWith('/2.png');
		expect(avatarUrl(user)).toMatch(/\/embed\/avatars\/[0-5]\.png$/);
	});
});
