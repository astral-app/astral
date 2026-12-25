import { expect, test } from 'bun:test';
import { readdirSync } from 'node:fs';
import { join } from 'node:path';

import type { EmojiEntry } from '~/studio/discord-data/emoji';

import { codepointsOf, emojiMatcher } from '~/studio/builders/emoji-names';

const { default: table } = await import('~/studio/discord-data/emoji.toml');
const entries = table.emoji as EmojiEntry[];
const match = emojiMatcher(entries);
const FLUENT = join(import.meta.dirname, '../../../../../packages/addons/emoji-packs/fluent/emoji');

test('every common set names the same emoji its own way', () => {
	const grinning = [
		'1f600.png',
		'1F600.svg',
		'u1f600.png',
		'emoji_u1f600.png',
		'grinning.png',
		'Grinning Face.webp',
		':grinning:.gif',
		'grinning_face_3d.png',
		'grinning-face_1f600.png',
		'png/128/emoji_u1f600.png',
		'grinning@2x.png',
		'grinning (1).png',
	];

	expect(grinning.map(match)).toEqual(grinning.map(() => '1f600'));
});

test('a picture gets the codepoints Discord asks for, whatever its set leaves out', () => {
	expect(match('2764.svg')).toBe('2764-fe0f');
	expect(match('emoji_u0023_20e3.png')).toBe('23-fe0f-20e3');
	expect(match('emoji_u1f3f3_200d_1f308.svg')).toBe('1f3f3-fe0f-200d-1f308');
	expect(match('1F575-1F3FB-200D-2642.svg')).toBe('1f575-1f3fb-200d-2642-fe0f');
	expect(match('thumbsup_tone1.png')).toBe('1f44d-1f3fb');
	expect(match('US.svg')).toBe('1f1fa-1f1f8');
	expect(match('GB-ENG.png')).toBe('1f3f4-e0067-e0062-e0065-e006e-e0067-e007f');
});

test('a name that is also a number means the emoji', () => {
	expect(match('100.png')).toBe('1f4af');
	expect(match('1234.png')).toBe('1f522');
	expect(match('bee.png')).toBe('1f41d');
});

test('anything else is left out', () => {
	for (const name of ['readme.png', 'logo.svg', 'a b c.png', 'face_of_nobody.png', '.png']) {
		expect(match(name)).toBeUndefined();
	}
});

test("Discord's emoji and every tone of them come back the same", () => {
	for (const { surrogates } of entries) {
		expect(match(`${codepointsOf(surrogates)}.png`)).toBe(codepointsOf(surrogates));
	}

	const wrong = readdirSync(FLUENT)
		.map((file) => file.replace(/\.png$/, ''))
		.filter((name) => !name.startsWith('00') && name.includes('1f3f') && name.includes('200d'))
		.filter((name) => match(`${name.replaceAll('-fe0f', '')}.png`) !== name);

	expect(wrong).toEqual([]);
});
