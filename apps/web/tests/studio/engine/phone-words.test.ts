import { expect, test } from 'bun:test';

import { wordsIn } from '../../../src/studio/engine/phone-words';
import sentences from '../../../../../crates/text/tests/unspaced.toml';

test('words written without spaces are the ones the native checks expect', () => {
	for (const sentence of Object.values(sentences as Record<string, string[]>).flat()) {
		const words = sentence.split('|');

		expect(wordsIn(words.join(''))).toEqual(words);
	}
});
