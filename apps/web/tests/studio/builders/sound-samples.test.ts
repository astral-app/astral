import { expect, test } from 'bun:test';

import {
	atLoudness,
	cutOut,
	longestSound,
	loudnessOf,
	outline,
	SAMPLE_RATE,
	sharedLoudness,
	wavFile,
	withoutSilence,
} from '~/studio/builders/sound-samples';

function tone(seconds: number, level: number): Float32Array<ArrayBuffer> {
	return Float32Array.from(
		{ length: SAMPLE_RATE * seconds },
		(_, place) => Math.sin(place / 10) * level,
	);
}

function joined(...parts: Float32Array[]): Float32Array<ArrayBuffer> {
	return Float32Array.from(parts.flatMap((part) => [...part]));
}

test('silence around a click is cut, with a little room left', () => {
	const recording = joined(tone(1, 0.001), tone(0.2, 0.5), tone(1, 0.001));
	const { from, to } = withoutSilence(recording);

	expect(from / SAMPLE_RATE).toBeCloseTo(0.99, 2);
	expect(to / SAMPLE_RATE).toBeCloseTo(1.3, 1);
	expect(withoutSilence(tone(1, 0))).toEqual({ from: 0, to: SAMPLE_RATE });
});

test('a cut starts and ends at rest, so it does not click', () => {
	const part = cutOut(tone(1, 0.8), { from: 100, to: 5100 });

	expect(part).toHaveLength(5000);
	expect(Math.abs(part[0])).toBe(0);
	expect(Math.abs(part[4999])).toBe(0);
	expect(outline(part, 10)[5]).toBeCloseTo(0.8, 1);
});

test('sounds end up equally loud, and none distorts', () => {
	const quiet = tone(0.5, 0.05);
	const middle = joined(tone(0.5, 0.2), tone(3, 0.002));
	const loud = tone(0.5, 0.9);
	const target = sharedLoudness([quiet, middle, loud, tone(1, 0)].map(loudnessOf));

	expect(target).toBeCloseTo(loudnessOf(middle), 5);

	for (const sound of [quiet, middle, loud]) {
		expect(loudnessOf(atLoudness(sound, target))).toBeCloseTo(target, 4);
	}

	expect(Math.max(...outline(atLoudness(quiet, 5), 1))).toBeCloseTo(0.95, 3);
	expect(atLoudness(tone(1, 0), target)).toEqual(tone(1, 0));
});

test('a WAV holds its samples as 16 bits in one channel', () => {
	const bytes = wavFile(Float32Array.from([0, 1, -1, 2]));
	const view = new DataView(bytes.buffer);
	const text = (from: number, to: number) => new TextDecoder().decode(bytes.subarray(from, to));

	expect(bytes).toHaveLength(52);
	expect([text(0, 4), text(8, 16), text(36, 40)]).toEqual(['RIFF', 'WAVEfmt ', 'data']);
	expect(view.getUint32(4, true)).toBe(44);
	expect(view.getUint32(24, true)).toBe(SAMPLE_RATE);
	expect([44, 46, 48, 50].map((at) => view.getInt16(at, true))).toEqual([
		0, 32_767, -32_767, 32_767,
	]);
});

test('only the ringtone may be long', () => {
	expect(longestSound('mute')).toBe(10);
	expect(longestSound('call_ringing')).toBe(30);
});
