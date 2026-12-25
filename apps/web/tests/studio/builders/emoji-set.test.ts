import { expect, mock, test } from 'bun:test';

mock.module('~/studio/engine/tools', () => ({
	parseToml: (text: string) => JSON.parse(text) as object,
	stringifyToml: (table: object) => JSON.stringify(table),
}));

const { emojiSetIn, setSummary } = await import('~/studio/builders/emoji-set');
const { emojiMatcher } = await import('~/studio/builders/emoji-names');
const { emptyEmojiPack, emojiPackFiles, emojiPackFrom } =
	await import('~/studio/builders/emoji-pack');
const { addonsIn, buildAddon } = await import('~/studio/workspace/addon-files');
const { moves } = await import('~/studio/builders/drawing');

const encode = (text: string) => new TextEncoder().encode(text);
const DRAWN = encode('drawn');
const MOVING = encode('RIFF....WEBPVP8X..........ANIM');
const match = emojiMatcher([
	{ surrogates: '😀', names: ['grinning'], category: 'people', skin_tones: false },
	{ surrogates: '🔥', names: ['fire'], category: 'nature', skin_tones: false },
]);

function png(path: string) {
	return Uint8Array.from([0x89, 0x50, 0x4e, 0x47, ...encode(path)]);
}

function file(path: string, bytes = path.endsWith('.png') ? png(path) : encode(path)) {
	return { path, read: async () => bytes };
}

function read(files: ReturnType<typeof file>[]) {
	return emojiSetIn(files, { match, draw: async () => DRAWN });
}

test('a set with several pictures of an emoji gives the best one', async () => {
	const set = await read([
		file('set/black/svg/1F600.svg'),
		file('set/png/72/1F600.png'),
		file('set/png/128/1F600.png'),
		file('set/png/512/1F600.png'),
		file('set/svg/1F525.svg'),
		file('set/72x72/1f525.png'),
	]);

	expect(set.emoji['1f600'].bytes).toEqual(png('set/png/128/1F600.png'));
	expect(set.emoji['1f525'].bytes).toEqual(DRAWN);
	expect(set.unmatched).toEqual([]);
});

test('a moving picture gets a still one, which astral needs to show either', async () => {
	const set = await read([file('grinning.webp', MOVING), file('fire.webp')]);

	expect(set.animated['1f600'].bytes).toEqual(MOVING);
	expect(set.emoji['1f600'].bytes).toEqual(DRAWN);
	expect(set.emoji['1f525'].bytes).toEqual(DRAWN);
	expect(set.animated['1f525']).toBeUndefined();
	expect(moves('image/gif', new Uint8Array())).toBe(true);
});

test('what was left out is said, and other files are ignored', async () => {
	const set = await read([
		file('grinning.png'),
		file('LICENSE'),
		file('__MACOSX/._fire.png'),
		file('logo.png'),
		{ path: 'fire.png', read: () => Promise.reject(new Error('gone')) },
	]);

	expect(setSummary(set)).toBe(
		"Added 1 emoji. 1 picture matched no emoji: logo.png. 1 picture couldn't be read: fire.png.",
	);
});

test('the credit for a set survives saving, export and import', () => {
	const pack = { ...emptyEmojiPack(), credit: 'Twemoji, CC BY 4.0' };
	const [{ text = '' }] = emojiPackFiles(pack);
	const built = buildAddon(
		{ kind: 'emoji-pack', name: 'Mine', source: text, files: [] },
		{ author: { name: 'ada', id: '7' }, permissions: () => [] },
	);

	expect(emojiPackFrom(text, []).credit).toBe(pack.credit);
	expect((JSON.parse(built.files[0].text ?? '') as { authors: object }).authors).toEqual([
		{ name: pack.credit, id: '0' },
		{ name: 'ada', id: '7' },
	]);

	const [imported] = addonsIn(
		[
			{ name: 'manifest.toml', bytes: encode(built.files[0].text ?? '') },
			{ name: 'emoji/1f600.png', bytes: DRAWN },
		],
		'file',
	);

	expect(imported.authors?.map(({ name }) => name)).toEqual([pack.credit, 'ada']);
});
