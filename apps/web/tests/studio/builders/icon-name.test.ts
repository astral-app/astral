import { describe, expect, test } from 'bun:test';

import { matchIconName } from '~/studio/builders/icon-name';

const KNOWN = new Set(['ic_mana_bell', 'ic_mana_arrow_small_right', 'ic_badge']);

describe('dropped icon names', () => {
	test('keep an exact name', () => {
		expect(matchIconName('ic_mana_bell@3x.png', KNOWN)).toBe('ic_mana_bell');
	});

	test('add a missing prefix and drop size and copy suffixes', () => {
		expect(matchIconName('bell.png', KNOWN)).toBe('ic_mana_bell');
		expect(matchIconName('ic_bell_24dp.png', KNOWN)).toBe('ic_mana_bell');
		expect(matchIconName('IC_MANA_BELL@2x (1).png', KNOWN)).toBe('ic_mana_bell');
		expect(matchIconName('arrow-small-right-xxhdpi.png', KNOWN)).toBe(
			'ic_mana_arrow_small_right',
		);
		expect(matchIconName('icons/badge.png', KNOWN)).toBe('ic_badge');
	});

	test('fall back to the cleaned name when nothing matches', () => {
		expect(matchIconName('My Logo@3x.png', KNOWN)).toBe('my_logo');
	});
});
