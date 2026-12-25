import { expect, test } from 'bun:test';
import { join } from 'node:path';

import { currentNews, parseNews } from '~/install/signer-news';

const entry = {
	tool: 'altstore',
	from: '2026-12-20',
	until: '2027-01-15',
	shown: '-29004',
	meaning: 'Try again later.',
	source: 'Report',
	href: 'https://github.com/altstoreio/AltStore/issues/1919',
};
const shown = {
	shown: entry.shown,
	meaning: entry.meaning,
	link: { label: entry.source, href: entry.href },
};
const shipped = join(import.meta.dir, '../../../../packages/release/signer-news.toml');

test('the shipped file reads like any TOML file', async () => {
	const text = await Bun.file(shipped).text();

	expect(parseNews(text)).toEqual((Bun.TOML.parse(text) as { entries: never[] }).entries);
});

test('news shows for its own tool until it expires', () => {
	expect(currentNews([entry], 'altstore', '2027-01-15')).toEqual([shown]);
	expect(currentNews([entry], 'altstore', '2027-01-16')).toEqual([]);
	expect(currentNews([entry], 'altstore', '2026-12-19')).toEqual([]);
	expect(currentNews([entry], 'feather', '2026-12-24')).toEqual([]);
	expect(currentNews([entry], undefined, '2026-12-24')).toEqual([]);
});

test('news without a safe link is left out', () => {
	const unsafe = { ...entry, href: 'javascript:alert(1)' };

	expect(currentNews([unsafe], 'altstore', '2026-12-24')).toEqual([]);
});
