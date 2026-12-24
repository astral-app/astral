import { createSignal } from 'solid-js';

const SNOW_KEY = 'astral.studio.snow';
const WINTER_MONTHS: readonly number[] = [11, 0, 1];

export type SnowChoice = 'on' | 'off' | null;

/**
 * Decides whether it snows: what the visitor chose, or the season when they never did.
 * @param choice The visitor's choice, or null.
 * @param date Today.
 * @returns True when it should snow.
 */
export function snowsOn(choice: SnowChoice, date: Date): boolean {
	return choice === null ? WINTER_MONTHS.includes(date.getMonth()) : choice === 'on';
}

function readChoice(): SnowChoice {
	try {
		const stored = localStorage.getItem(SNOW_KEY);

		return stored === 'on' || stored === 'off' ? stored : null;
	} catch {
		return null;
	}
}

const [choice, setChoice] = createSignal<SnowChoice>(readChoice());

/** @returns True while it snows in the studio. */
export function snowing(): boolean {
	return snowsOn(choice(), new Date());
}

/**
 * Turns the snow on or off, remembered across visits.
 * @param on Whether it should snow.
 */
export function setSnowing(on: boolean) {
	const next = on ? 'on' : 'off';

	setChoice(next);

	try {
		localStorage.setItem(SNOW_KEY, next);
	} catch {
		return;
	}
}
