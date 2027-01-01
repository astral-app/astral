import { describe, expect, test } from 'bun:test';

import {
	type TrailLink,
	doubtText,
	editorPlace,
	linkText,
	momentOf,
	sourceText,
	wordAround,
	wordsOf,
} from '~/studio/word-trail';

const LINK: TrailLink = {
	kind: 'called',
	name: 'gsub',
	field: null,
	line: { chunk: 'studio.draft/lib.text', line: 12 },
	text: 'hello',
	word: 'hello',
	times: 1,
	sure: true,
	beside: [],
};

describe('wordAround', () => {
	test('finds the word a place is in, with the text in front of it', () => {
		expect(wordAround('hey Zoë, hi', 6)).toEqual({ before: 'hey ', word: 'Zoë' });
	});

	test('finds nothing between words', () => {
		expect(wordAround('a -- b', 3)).toBeUndefined();
	});

	test('keeps the places of repeated words apart', () => {
		expect(wordsOf('no no').map(({ before }) => before)).toEqual(['', 'no ']);
	});
});

describe('trail text', () => {
	test('names an event with its field and leads to its moment', () => {
		const source = {
			source: 'event',
			name: 'MESSAGE_CREATE',
			field: 'content',
			moment: 7,
		} as const;

		expect(sourceText(source)).toBe('MESSAGE_CREATE event, field content');
		expect(momentOf(source)).toEqual({ moment: 7 });
	});

	test('says when the source is lost', () => {
		expect(sourceText({ source: 'bytes' })).toContain('is lost');
		expect(momentOf({ source: 'bytes' })).toBeUndefined();
	});

	test('says that a step changed the word', () => {
		expect(doubtText(LINK)).toBeUndefined();
		expect(doubtText({ ...LINK, sure: false })).toContain('changed the word');
	});

	test('names what a step did', () => {
		expect(linkText(LINK)).toBe('Went through gsub');
	});
});

describe('editorPlace', () => {
	test('leads to the file of a module', () => {
		expect(editorPlace('studio.draft', LINK.line)).toEqual({ line: 12, path: 'lib/text.lua' });
	});

	test('leads nowhere for the code of another addon', () => {
		expect(editorPlace('studio.other', LINK.line)).toBeUndefined();
	});
});
