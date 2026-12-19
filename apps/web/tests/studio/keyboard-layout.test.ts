import { describe, expect, test } from 'bun:test';

import {
	autocorrect,
	deleteBack,
	keyRows,
	keyboardHeight,
	pickSuggestion,
	startsSentence,
	suggestions,
	typeText,
} from '~/studio/sim/keyboard/keyboard-layout';

describe('simulated keyboard', () => {
	test('lays out each platform like its own keyboard', () => {
		const ios = keyRows('ios', 'letters');
		const android = keyRows('android', 'letters');

		expect(ios[0].map((key) => key.value).join('')).toBe('qwertyuiop');
		expect(ios[3].map((key) => key.label)).toEqual(['123', '☺', 'space', 'return']);
		expect(android[3].map((key) => key.label)).toEqual(['?123', ',', '☺', '', '.', '↵']);
		expect(
			keyRows('android', 'numbers')[1]
				.map((key) => key.value)
				.join(''),
		).toBe('@#$_&-+()/');
		expect(keyboardHeight('ios')).toBeGreaterThan(keyboardHeight('android'));
	});

	test('types, deletes whole emoji and corrects finished words', () => {
		expect(typeText('helo', 2, 2, 'l')).toEqual({ value: 'hello', caret: 3 });
		expect(deleteBack('hi 👍🏽', 7, 7)).toEqual({ value: 'hi ', caret: 3 });
		expect(deleteBack('abc', 0, 2)).toEqual({ value: 'c', caret: 0 });
		expect(autocorrect('i think teh', 11)).toEqual({ value: 'i think the', caret: 11 });
		expect(autocorrect('Dont', 4).value).toBe("Don't");
		expect(autocorrect('fine', 4).value).toBe('fine');
	});

	test('suggests the typed word, then completions, and picks one', () => {
		const offered = suggestions('see you tom');

		expect(offered[0]).toEqual({ label: '“tom”', word: 'tom', best: false });
		expect(offered[1]).toEqual({ label: 'tomorrow', word: 'tomorrow', best: true });
		expect(suggestions('').map((suggestion) => suggestion.word)).toEqual(['I', 'The', "I'm"]);
		expect(pickSuggestion('see you tom', 11, 'tomorrow')).toEqual({
			value: 'see you tomorrow ',
			caret: 17,
		});
		expect(startsSentence('done. ')).toBe(true);
		expect(startsSentence('not yet ')).toBe(false);
	});
});
