import { expect, spyOn, test } from 'bun:test';
import { flush } from 'solid-js';

import type { VisualKind } from '~/studio/studio';

import { openStudio } from '../open-studio';

const { edit } = await import('~/studio/builders/editable');
const { packedFile } = await import('~/studio/builders/icon-pack');
const { soundFile } = await import('~/studio/builders/sound-pack');

type Opened = ReturnType<typeof openStudio>['studio'];
type Step = (studio: Opened, index: number) => void;

function picture(...bytes: number[]) {
	return packedFile('picture.png', new Uint8Array(bytes));
}

const STEPS: Partial<Record<VisualKind, Step>> = {
	theme: ({ theme }, index) =>
		edit(theme, (draft) =>
			index === 5
				? draft.colors.splice(1, 2)
				: draft.colors.push({ from: 'FF000000', to: `FF00000${index}` }),
		),
	'icon-pack': ({ iconPack }, index) =>
		edit(iconPack, (draft) => {
			if (index % 3 === 2) {
				delete draft.icons[`icon${index - 1}`];
			} else {
				draft.icons[`icon${index}`] = picture(index, 7);
			}
		}),
	'emoji-pack': ({ emojiPack }, index) =>
		edit(emojiPack, (draft) => {
			if (index % 3 === 2) {
				delete draft.emoji[`1f60${index - 1}`];
			} else {
				draft.emoji[`1f60${index}`] = picture(index);
			}
		}),
	'font-pack': ({ fontPack }, index) =>
		edit(fontPack, (draft) => {
			draft.faces.bold =
				index % 2 === 0
					? { name: '', file: { ...picture(index), name: 'Bold.ttf' } }
					: { name: '', file: null };
		}),
	'sound-pack': ({ soundPack }, index) =>
		edit(soundPack, (draft) => {
			if (index % 2 === 0) {
				draft.sounds.mute = soundFile('mp3', new Uint8Array([index]));
			} else {
				delete draft.sounds.mute;
			}
		}),
	shader: ({ shader }, index) =>
		edit(shader, (draft) => {
			if (index % 5 === 4) {
				draft.colors.splice(0, 2);
			} else {
				draft.colors.push(`#00000${index}`);
			}
		}),
};

function builder(kind: VisualKind) {
	const { studio } = openStudio();

	studio.mode = kind;
	studio.startHistory();

	return studio;
}

for (const [kind, step] of Object.entries(STEPS) as [VisualKind, Step][]) {
	test(`ten edits of a ${kind} undo to the files it started with and redo to the edited ones`, () => {
		const studio = builder(kind);
		const files = [studio.packed(kind)];

		for (let index = 0; index < 10; index += 1) {
			step(studio, index);
			flush();
			files.push(studio.packed(kind));
		}

		expect(studio.edits.past).toHaveLength(10);

		for (const expected of files.toReversed().slice(1)) {
			studio.travel(1);
			expect(studio.packed(kind)).toEqual(expected);
		}

		expect(studio.edits.past).toHaveLength(0);
		studio.travel(-10);
		expect(studio.packed(kind)).toEqual(files[10]);
	});
}

test('typing and a dragged slider undo as one step, and each step says what changed', () => {
	const studio = builder('shader');

	for (const code of ['a', 'ab', 'abc']) {
		edit(studio.shader, (draft) => (draft.code = code));
	}

	for (const speed of [1.1, 1.5, 2]) {
		edit(studio.shader, (draft) => (draft.speed = speed));
	}

	edit(studio.shader, (draft) => draft.colors.push('#000000', '#FFFFFF'));
	flush();

	expect(studio.edits.past.map(({ label }) => label)).toEqual([
		'Changed the code',
		'Changed the speed',
		'Added 2 colours',
	]);
	studio.travel(2);
	expect(studio.shader.speed).toBe(1);
	expect(studio.shader.code).toBe('abc');
});

test('a removed picture keeps its address until its step is gone', () => {
	const freed = spyOn(URL, 'revokeObjectURL');
	const studio = builder('icon-pack');

	edit(studio.iconPack, (draft) => (draft.icons.bell = picture(1, 2, 3)));
	flush();

	const { url } = studio.iconPack.icons.bell;

	edit(studio.iconPack, (draft) => delete draft.icons.bell);
	flush();
	expect(freed).not.toHaveBeenCalled();
	studio.travel(1);
	expect(studio.iconPack.icons.bell).toMatchObject({ url, bytes: new Uint8Array([1, 2, 3]) });

	studio.travel(-1);
	studio.startHistory();
	expect(freed.mock.calls).toEqual([[url]]);
	freed.mockRestore();
});

test('the oldest steps go once removed files take too much memory', () => {
	const studio = builder('icon-pack');

	for (let index = 0; index < 8; index += 1) {
		const icon = packedFile('large.png', new Uint8Array(20 * 1024 * 1024));

		edit(studio.iconPack, (draft) => (draft.icons.bell = icon));
		flush();
	}

	expect(studio.edits.past.length).toBeLessThan(6);
	expect(studio.edits.past.length).toBeGreaterThan(1);
});

test('typed TOML shares the list with the form, also while it does not parse', () => {
	const studio = builder('theme');

	edit(studio.theme, (draft) => (draft.radius = 2));
	flush();
	studio.setView('toml');
	flush();

	const { themeText } = studio;

	studio.editThemeText('{ broken');
	flush();
	expect(studio.themeInvalid).toBe(true);
	studio.travel(1);
	expect(studio.themeText).toBe(themeText);
	expect(studio.themeInvalid).toBe(false);
	studio.travel(-1);
	expect(studio.themeText).toBe('{ broken');
	expect(studio.themeInvalid).toBe(true);
	studio.travel(2);
	expect(studio.theme.radius).not.toBe(2);
});
