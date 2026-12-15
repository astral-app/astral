import { describe, expect, test } from 'bun:test';

import { loadPalette } from '~/playground/colors';

const THEMES = new URL('../../../../docs/themes/', import.meta.url);

function reading(requested: string[]) {
	return async (path: string) => {
		requested.push(path);
		const file = Bun.file(new URL(path, THEMES));

		return (await file.exists()) ? file.text() : '';
	};
}

describe('loadPalette', () => {
	test('reads the Android token file when the phone is on Android', async () => {
		const requested: string[] = [];
		await loadPalette(reading(requested), 'light', 'android');

		expect(requested).toContain('palettes/phoenix-tokens-android.toml');
		expect(requested).not.toContain('palettes/phoenix-tokens.toml');
	});

	test('both platforms agree on a named token', async () => {
		const ios = await loadPalette(reading([]), 'light', 'ios');
		const android = await loadPalette(reading([]), 'light', 'android');

		expect(android.tokens.TEXT_DEFAULT).toBe(ios.tokens.TEXT_DEFAULT);
	});
});
