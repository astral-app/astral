import { createSignal } from 'solid-js';

const SOUND_KEY = 'astral.studio.sound';
const DECEMBER = 11;
const JANUARY = 0;
const LAST_JANUARY_DAY = 6;

export type Track = 'music' | 'chimes';
export type TrackChoice = { on: boolean; volume: number };
export type SoundChoice = Record<Track, TrackChoice>;

const DEFAULTS: SoundChoice = {
	music: { on: true, volume: 0.35 },
	chimes: { on: true, volume: 0.3 },
};

/**
 * Tells whether the Christmas chimes belong to a day: from December until Epiphany.
 * @param date The day.
 * @returns True in the Christmas season.
 */
export function isChristmas(date: Date): boolean {
	return (
		date.getMonth() === DECEMBER ||
		(date.getMonth() === JANUARY && date.getDate() <= LAST_JANUARY_DAY)
	);
}

function readTrack(stored: unknown, fallback: TrackChoice): TrackChoice {
	const track = (stored ?? {}) as Partial<TrackChoice>;
	const volume = Number(track.volume ?? fallback.volume);

	return {
		on: typeof track.on === 'boolean' ? track.on : fallback.on,
		volume: Number.isFinite(volume) ? Math.min(1, Math.max(0, volume)) : fallback.volume,
	};
}

/**
 * Reads the stored sound settings; whatever is missing or broken gets its default.
 * @param text The stored text, or null.
 * @returns Both tracks' settings.
 */
export function parseSound(text: string | null): SoundChoice {
	let stored: Partial<Record<Track, unknown>> = {};

	try {
		stored = (JSON.parse(text ?? '{}') ?? {}) as typeof stored;
	} catch {
		stored = {};
	}

	return {
		music: readTrack(stored.music, DEFAULTS.music),
		chimes: readTrack(stored.chimes, DEFAULTS.chimes),
	};
}

function readChoice(): SoundChoice {
	try {
		return parseSound(localStorage.getItem(SOUND_KEY));
	} catch {
		return DEFAULTS;
	}
}

const [choice, setChoice] = createSignal<SoundChoice>(readChoice());

/** @returns The visitor's sound settings. */
export const sound = choice;

/**
 * How loud a track plays now: silent when it is off, and the chimes only at Christmas.
 * @param track The track.
 * @returns The volume, from 0 to 1.
 */
export function loudness(track: Track): number {
	const { on, volume } = choice()[track];
	const inSeason = track === 'music' || isChristmas(new Date());

	return on && inSeason ? volume : 0;
}

/**
 * Changes one track's settings, remembered across visits.
 * @param track The track.
 * @param change What to change.
 */
export function setSound(track: Track, change: Partial<TrackChoice>) {
	const next = { ...choice(), [track]: { ...choice()[track], ...change } };

	setChoice(next);

	try {
		localStorage.setItem(SOUND_KEY, JSON.stringify(next));
	} catch {
		return;
	}
}
