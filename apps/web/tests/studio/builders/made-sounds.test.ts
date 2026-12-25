import { expect, mock, test } from 'bun:test';

const TAIL = 'astral\0\0';

await mock.module('~/studio/engine/tools', () => ({
	soundWav: (_: unknown, event: string) => btoa(`${event}${TAIL}`),
	parseToml: () => ({}),
	stringifyToml: () => '',
}));

const { fillPack, soundsToMake, wasMade } = await import('~/studio/builders/made-sounds');
const { emptySoundPack, soundFile } = await import('~/studio/builders/sound-pack');

const SOUND = {
	voice: 'Soft',
	tune: 'Single',
	pitch: 0,
	length: 0,
	brightness: 0,
	echo: 0,
	slide: 0,
} as const;

test('making a pack fills every sound and keeps uploaded files', () => {
	const pack = emptySoundPack();
	const mine = soundFile('mp3', new Uint8Array([1, 2, 3]));

	pack.sounds.mute = mine;
	expect(soundsToMake(pack)).toHaveLength(13);
	fillPack(pack, SOUND);

	expect(pack.sounds.mute).toBe(mine);
	expect(wasMade(mine)).toBe(false);
	expect(wasMade(pack.sounds.call_ringing!)).toBe(true);
	expect(pack.sounds.call_ringing!.extension).toBe('wav');
	expect(soundsToMake(pack)).toHaveLength(13);
});
