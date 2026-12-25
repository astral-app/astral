import { expect, test } from 'bun:test';

import type { TextPart } from '~/studio/engine/rust/lint-flow-text.gen';
import { samePhrase, tidied, withValue } from '~/studio/flow/phrase';

const text = (words: string): TextPart => ({ part: 'text', text: words });
const value = (code: string): TextPart => ({ part: 'value', code });

test('a value goes in at the cursor', () => {
	expect(withValue([text('Hi there')], { part: 0, offset: 3 }, 'name')).toEqual([
		text('Hi '),
		value('name'),
		text('there'),
	]);
	expect(withValue([value('a'), text('b')], { part: 0, offset: 0 }, 'c')).toEqual([
		value('c'),
		value('a'),
		text('b'),
	]);
});

test('a value goes to the end when the cursor was not in the text', () => {
	expect(withValue([text('Hi ')], undefined, 'name')).toEqual([text('Hi '), value('name')]);
	expect(withValue([], undefined, 'name')).toEqual([value('name')]);
});

test('typed brackets are not a value', () => {
	expect(tidied([text('{'), text(''), text('name}')])).toEqual([text('{name}')]);
	expect(samePhrase([text('{name}')], [text('{'), value('name'), text('}')])).toBe(false);
});
