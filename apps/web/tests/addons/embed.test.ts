import { expect, test } from 'bun:test';

import { addonEmbed } from '~/addons/embed';
import type { Addon } from '~/addons/types';

const addon: Addon = {
	id: 'astral.sample',
	kind: 'plugin',
	name: 'Sample <b>',
	description: 'Shows *samples*.',
	version: '1.2.3',
	authors: [{ name: 'adrian', id: '1' }],
	platforms: [],
	size: 2048,
	source: 'https://github.com/astral-app/astral',
	releases: [
		{
			version: '1.2.3',
			date: '2027-01-02',
			sha: 'abc',
			changes: [{ type: 'added', text: 'A first change', sha: 'abc' }],
		},
	],
	permissions: [],
	settings: [],
};

const read = (written: string) => JSON.parse(written).component;

test('a link shows the addon, what is new and a button that opens it in astral', () => {
	const written = addonEmbed(addon);
	const { type, components } = read(written);
	const [header, gallery, news, , buttons] = components;

	expect(type).toBe(17);
	expect(written).not.toContain('<');
	expect(header.components[1].content).toBe(String.raw`Shows \*samples\*\.`);
	expect(header.accessory.media.url).toBe('https://astral.llc/og/astral.sample-tile.png?v=1.2.3');
	expect(gallery.items[0].media.url).toBe(
		'https://astral.llc/catalog/pages/plugin/astral.sample/card.png?v=1.2.3',
	);
	expect(news.content).toBe('**New in 1.2.3**\n- A first change');
	expect(buttons.components[0].url).toBe('https://astral.llc/addons/astral.sample?open=astral');
});

test('a theme shows its preview in its own colour', () => {
	const theme = { accent: '#F97316', swatches: [] };
	const { accent_color, components } = read(addonEmbed({ ...addon, kind: 'theme', theme }));

	expect(accent_color).toBe(0xf97316);
	expect(components[1].items[0].media.url).toContain('/pages/theme/astral.sample/card.png');
});

test('long news is left out before the embed passes the limit', () => {
	const changes = Array.from({ length: 3 }, () => ({
		type: 'added' as const,
		text: '…'.repeat(200),
		sha: '',
	}));
	const written = addonEmbed({
		...addon,
		authors: Array.from({ length: 12 }, () => ({ name: 'a'.repeat(120), id: '1' })),
		releases: [{ version: '1', date: '', sha: '', changes }],
	});

	expect(new TextEncoder().encode(written).length).toBeLessThanOrEqual(3000);
	expect(written).toContain('card.png');
	expect(written).not.toContain('New in');
});
