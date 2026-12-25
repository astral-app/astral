import { expect, test } from 'bun:test';

import { isListingSearch } from '../scripts/listing-search';

const asked = (address: string) => isListingSearch(`https://astral.test${address}`);

test('an address with a search gets its own results, not the prerendered page', () => {
	expect(asked('/addons/plugins?q=translate')).toBe(true);
	expect(asked('/addons/themes/?sort=name')).toBe(true);
});

test('every other address keeps its prerendered page', () => {
	expect(asked('/addons/plugins')).toBe(false);
	expect(asked('/addons/plugins?')).toBe(false);
	expect(asked('/addons/astral.translate?q=translate')).toBe(false);
	expect(asked('/studio?mode=theme')).toBe(false);
});
