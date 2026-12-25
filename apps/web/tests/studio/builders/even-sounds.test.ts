import { expect, mock, test } from 'bun:test';

await mock.module('~/studio/engine/tools', () => ({
	soundWav: () => '',
	parseToml: () => ({}),
	stringifyToml: () => '',
}));

const { evenSounds } = await import('~/studio/builders/even-sounds');
const { MADE_HERE_CHUNK, wasMade } = await import('~/studio/builders/made-sounds');
const { emptySoundPack, soundFile } = await import('~/studio/builders/sound-pack');
const { wavFile } = await import('~/studio/builders/sound-samples');

function tone(level: number): Float32Array<ArrayBuffer> {
	return Float32Array.from({ length: 6400 }, (_, place) => Math.sin(place / 10) * level);
}

async function read(bytes: Uint8Array): Promise<Float32Array<ArrayBuffer>> {
	if (bytes.length < 44) {
		throw new Error('not a sound');
	}

	const view = new DataView(bytes.buffer);

	return Float32Array.from(
		{ length: view.getUint32(40, true) / 2 },
		(_, place) => view.getInt16(44 + place * 2, true) / 32_767,
	);
}

test('sounds out of line change, and one astral made can still be made again', async () => {
	const pack = emptySoundPack();

	pack.sounds.mute = soundFile('wav', wavFile(tone(0.1), MADE_HERE_CHUNK));
	pack.sounds.unmute = soundFile('wav', wavFile(tone(0.4)));
	pack.sounds.deafen = soundFile('wav', wavFile(tone(0.42)));
	pack.sounds.message1 = soundFile('caf', new Uint8Array([1]));

	const { sounds, unread } = await evenSounds(pack, read);

	expect(Object.keys(sounds)).toEqual(['mute']);
	expect(unread).toEqual(['message1']);
	expect(wasMade(sounds.mute!)).toBe(true);
	expect(Math.max(...(await read(sounds.mute!.bytes)))).toBeCloseTo(0.4, 2);
	expect(new DataView(sounds.mute!.bytes.buffer).getUint32(4, true)).toBe(
		sounds.mute!.bytes.length - 8,
	);
});
