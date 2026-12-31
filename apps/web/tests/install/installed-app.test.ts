import { expect, test } from 'bun:test';
import { join } from 'node:path';

import { updateRoute } from '~/install/android-routes';
import { installedDiscord } from '~/install/installed-app';

const published = join(import.meta.dir, '../../public');
const answering = (apps: { platform: string; id?: string; version?: string }[]) => ({
	getInstalledRelatedApps: () => Promise.resolve(apps),
});

test('the browser says which version of the patched app is here', async () => {
	const app = { platform: 'play', id: 'com.discord', version: '359.11 - Stable' };

	expect(await installedDiscord(answering([app]))).toBe('359.11');
	expect(await installedDiscord(answering([{ platform: 'play', id: 'com.discord' }]))).toBe('');
	expect(updateRoute('359.11').detail).toContain('Discord 359.11 with astral');
	expect(updateRoute('').detail).toStartWith('astral is already on this phone.');
});

test('a browser that can not tell changes nothing', async () => {
	expect(await installedDiscord({})).toBeUndefined();
	expect(await installedDiscord(answering([]))).toBeUndefined();
	expect(
		await installedDiscord({ getInstalledRelatedApps: () => Promise.reject(new Error('no')) }),
	).toBeUndefined();
});

test('the site names the same app in both of its statements', async () => {
	const [statement] = await Bun.file(join(published, '.well-known/assetlinks.json')).json();
	const manifest = await Bun.file(join(published, 'install.webmanifest')).json();

	expect(statement.target.package_name).toBe(manifest.related_applications[0].id);
	expect(statement.target.sha256_cert_fingerprints[0]).toMatch(/^([\dA-F]{2}:){31}[\dA-F]{2}$/);
});
