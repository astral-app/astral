export type Instrument = 'keys' | 'bass' | 'lead' | 'kick' | 'snare' | 'hat' | 'chime';

/** A note: when it starts and how long it lasts in beats, its MIDI pitch and how hard it is played. */
export type Note = {
	instrument: Instrument;
	beat: number;
	length: number;
	pitch: number;
	force: number;
};
type Chord = { bass: number; notes: readonly number[] };
type Chance = () => number;

export const BEATS_PER_BAR = 4;
const BARS_PER_LOOP = 4;
const BARS_PER_PART = 16;
const QUIET_BARS = 2;
const SWING = 0.09;
const LEAD_NOTES = [72, 74, 76, 79, 81, 84] as const;
const CHIME_NOTES = [84, 86, 88, 91, 93, 96] as const;
const LEAD_CHANCE = 0.55;
const CHIME_CHANCE = 0.4;
const KEYS_AGAIN_CHANCE = 0.6;
const GHOST_KICK_CHANCE = 0.45;

const LOOPS: readonly (readonly Chord[])[] = [
	[
		{ bass: 38, notes: [53, 57, 60, 64] },
		{ bass: 43, notes: [53, 57, 59, 64] },
		{ bass: 36, notes: [52, 55, 59, 62] },
		{ bass: 33, notes: [55, 59, 60, 64] },
	],
	[
		{ bass: 41, notes: [52, 55, 57, 60] },
		{ bass: 40, notes: [50, 55, 59, 62] },
		{ bass: 38, notes: [53, 57, 60, 64] },
		{ bass: 36, notes: [52, 55, 59, 62] },
	],
	[
		{ bass: 33, notes: [55, 59, 60, 64] },
		{ bass: 41, notes: [52, 55, 57, 60] },
		{ bass: 36, notes: [52, 55, 59, 62] },
		{ bass: 43, notes: [50, 55, 59, 64] },
	],
];

function pick<Item>(items: readonly Item[], chance: Chance): Item {
	return items[Math.floor(chance() * items.length)] as Item;
}

function chordNotes(chord: Chord, chance: Chance): Note[] {
	const strum = (beat: number, length: number, force: number) =>
		chord.notes.map((pitch, index) => ({
			instrument: 'keys' as const,
			beat: beat + index * 0.03,
			length,
			pitch,
			force: force * (0.85 + chance() * 0.3),
		}));

	return [
		...strum(0, 2.6, 0.5),
		...(chance() < KEYS_AGAIN_CHANCE ? strum(2.5 + SWING, 1.3, 0.32) : []),
		{ instrument: 'bass', beat: 0, length: 1.7, pitch: chord.bass, force: 0.7 },
		{ instrument: 'bass', beat: 2.5 + SWING, length: 1.2, pitch: chord.bass, force: 0.5 },
	];
}

function drumNotes(chance: Chance): Note[] {
	const hit = (instrument: Instrument, beat: number, force: number): Note => ({
		instrument,
		beat,
		length: 0.25,
		pitch: 0,
		force,
	});
	const hats = Array.from({ length: BEATS_PER_BAR * 2 }, (_, index) =>
		hit('hat', index / 2 + (index % 2 ? SWING : 0), (index % 2 ? 0.2 : 0.32) + chance() * 0.12),
	);

	return [
		hit('kick', 0, 0.8),
		hit('kick', 2.5 + SWING, 0.6),
		...(chance() < GHOST_KICK_CHANCE ? [hit('kick', 1.5 + SWING, 0.35)] : []),
		hit('snare', 1.02, 0.5),
		hit('snare', 3.02, 0.55),
		...hats,
	];
}

function phrase(
	instrument: Instrument,
	scale: readonly number[],
	shape: { count: number; step: number; length: number; force: number },
	chance: Chance,
): Note[] {
	let place = Math.floor(chance() * scale.length);
	const start = Math.floor(chance() * 3) / 2;

	return Array.from({ length: shape.count }, (_, index) => {
		place = Math.min(scale.length - 1, Math.max(0, place + pick([-2, -1, 1, 2], chance)));

		return {
			instrument,
			beat: start + index * shape.step,
			length: shape.length,
			pitch: scale[place] ?? 0,
			force: shape.force * (0.7 + chance() * 0.5),
		};
	});
}

/**
 * Writes one bar of the endless lo-fi piece, with the Christmas chimes on top.
 * @param bar The bar's number, from 0.
 * @param chance A source of random numbers from 0 to 1.
 * @returns The bar's notes, whose beats count from its start.
 */
export function writeBar(bar: number, chance: Chance): Note[] {
	const part = Math.floor(bar / BARS_PER_PART);
	const loop = LOOPS[part % LOOPS.length] ?? [];
	const chord = loop[bar % BARS_PER_LOOP] as Chord;
	const drums = bar % BARS_PER_PART >= QUIET_BARS;
	const notes = [...chordNotes(chord, chance), ...(drums ? drumNotes(chance) : [])];

	if (chance() < LEAD_CHANCE) {
		const count = 2 + Math.floor(chance() * 3);

		notes.push(
			...phrase('lead', LEAD_NOTES, { count, step: 0.75, length: 1.4, force: 0.3 }, chance),
		);
	}

	if (chance() < CHIME_CHANCE) {
		const count = 1 + Math.floor(chance() * 4);

		notes.push(
			...phrase('chime', CHIME_NOTES, { count, step: 0.5, length: 4, force: 0.4 }, chance),
		);
	}

	return notes;
}
