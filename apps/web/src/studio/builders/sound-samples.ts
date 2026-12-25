/** How many samples of a recorded or cut sound play each second, the same as those astral makes. */
export const SAMPLE_RATE = 32_000;

const LONGEST_SECONDS = 10;
const LONGEST_RING_SECONDS = 30;
const WINDOW = SAMPLE_RATE / 50;
const SILENCE_BELOW_PEAK = 0.05;
const SILENCE = 0.003;
const LEAD_IN = SAMPLE_RATE / 100;
const TAIL = SAMPLE_RATE / 10;
const FADE = SAMPLE_RATE / 200;
const LOUD_PART = 0.1;
const LOUDEST_PEAK = 0.95;
const HEADER = 44;
const SAMPLE_BYTES = 2;
const FULL_SCALE = 32_767;

/** Where a cut starts and ends, in samples. */
export type Cut = { from: number; to: number };

/**
 * How long a sound in a pack may be.
 * @param sound The sound's name; the ringtone may be longer.
 * @returns The limit in seconds.
 */
export function longestSound(sound: string): number {
	return sound === 'call_ringing' ? LONGEST_RING_SECONDS : LONGEST_SECONDS;
}

function windows(samples: Float32Array): number[] {
	const levels: number[] = [];

	for (let start = 0; start < samples.length; start += WINDOW) {
		const part = samples.subarray(start, start + WINDOW);
		const power = part.reduce((sum, sample) => sum + sample * sample, 0) / part.length;

		levels.push(Math.sqrt(power));
	}

	return levels;
}

function peakOf(samples: Float32Array): number {
	return samples.reduce((peak, sample) => Math.max(peak, Math.abs(sample)), 0);
}

/**
 * Finds the sound between the silence at a recording's start and end.
 * @param samples The recording.
 * @returns The part to keep, all of it when it's silent throughout.
 */
export function withoutSilence(samples: Float32Array): Cut {
	const levels = windows(samples);
	const loudest = levels.reduce((most, level) => Math.max(most, level), 0);
	const heard = (level: number) => level > Math.max(SILENCE, loudest * SILENCE_BELOW_PEAK);
	const first = levels.findIndex(heard);

	if (first === -1) {
		return { from: 0, to: samples.length };
	}

	return {
		from: Math.max(0, first * WINDOW - LEAD_IN),
		to: Math.min(samples.length, (levels.findLastIndex(heard) + 1) * WINDOW + TAIL),
	};
}

/**
 * Cuts a part out of a recording and fades its edges, so it doesn't click.
 * @param samples The recording.
 * @param cut The part to keep.
 * @returns The part.
 */
export function cutOut(samples: Float32Array, { from, to }: Cut): Float32Array<ArrayBuffer> {
	const part = Float32Array.from(samples.subarray(from, to));
	const fade = Math.min(FADE, Math.floor(part.length / 2));

	for (let step = 0; step < fade; step += 1) {
		part[step] *= step / fade;
		part[part.length - 1 - step] *= step / fade;
	}

	return part;
}

/**
 * How loud a sound seems: the level of its loudest tenth, so a long quiet end doesn't count.
 * @param samples The sound.
 * @returns The level from 0 to 1.
 */
export function loudnessOf(samples: Float32Array): number {
	const levels = windows(samples).toSorted((first, second) => second - first);
	const loud = levels.slice(0, Math.max(1, Math.round(levels.length * LOUD_PART)));

	return Math.sqrt(loud.reduce((sum, level) => sum + level * level, 0) / loud.length);
}

/**
 * Picks the loudness a pack's sounds are brought to.
 * @param levels How loud each sound is.
 * @returns The middle one, or 0 when every sound is silent.
 */
export function sharedLoudness(levels: number[]): number {
	const heard = levels
		.filter((level) => level > SILENCE)
		.toSorted((first, second) => first - second);

	return heard[Math.floor(heard.length / 2)] ?? 0;
}

/**
 * Makes a sound as loud as asked, or as loud as it can be without distorting.
 * @param samples The sound.
 * @param loudness The loudness to reach.
 * @returns The sound, unchanged when it's silent.
 */
export function atLoudness(
	samples: Float32Array<ArrayBuffer>,
	loudness: number,
): Float32Array<ArrayBuffer> {
	const level = loudnessOf(samples);

	if (level <= SILENCE) {
		return samples;
	}

	const gain = Math.min(loudness / level, LOUDEST_PEAK / peakOf(samples));

	return samples.map((sample) => sample * gain);
}

/**
 * Writes a sound as a WAV file: one channel of 16-bit samples.
 * @param samples The sound.
 * @param more Chunks to write after the samples.
 * @returns The file's contents.
 */
export function wavFile(samples: Float32Array, more = new Uint8Array()): Uint8Array<ArrayBuffer> {
	const data = samples.length * SAMPLE_BYTES;
	const bytes = new Uint8Array(HEADER + data + more.length);
	const view = new DataView(bytes.buffer);
	const name = (at: number, text: string) => bytes.set(new TextEncoder().encode(text), at);

	name(0, 'RIFF');
	view.setUint32(4, bytes.length - 8, true);
	name(8, 'WAVEfmt ');
	view.setUint32(16, 16, true);
	view.setUint16(20, 1, true);
	view.setUint16(22, 1, true);
	view.setUint32(24, SAMPLE_RATE, true);
	view.setUint32(28, SAMPLE_RATE * SAMPLE_BYTES, true);
	view.setUint16(32, SAMPLE_BYTES, true);
	view.setUint16(34, SAMPLE_BYTES * 8, true);
	name(36, 'data');
	view.setUint32(40, data, true);
	bytes.set(more, HEADER + data);

	for (const [place, sample] of samples.entries()) {
		const level = Math.max(-1, Math.min(1, sample));

		view.setInt16(HEADER + place * SAMPLE_BYTES, Math.round(level * FULL_SCALE), true);
	}

	return bytes;
}

/**
 * Sums a sound up as the heights of a drawing.
 * @param samples The sound.
 * @param count How many heights.
 * @returns The loudest sample of each part, from 0 to 1.
 */
export function outline(samples: Float32Array, count: number): number[] {
	const step = samples.length / count;

	return Array.from({ length: count }, (_, place) =>
		peakOf(samples.subarray(Math.floor(place * step), Math.ceil((place + 1) * step))),
	);
}
