import type { ActivityEntry, ApiCall } from '~/studio/activity';
import type { PhoneFrame } from '~/studio/engine/phone';

export type RecentFrame = { at: number; frame: PhoneFrame };

export const SCRUB_WINDOW_MS = 10_000;
const MOST_FRAMES = 1200;

/**
 * Adds a frame to the recent ones, dropping those older than the scrub window.
 * @param recent The frames kept, oldest first.
 * @param added The new frame.
 * @returns The frames to keep.
 */
export function keepRecent(recent: RecentFrame[], added: RecentFrame): RecentFrame[] {
	const since = added.at - SCRUB_WINDOW_MS;
	const first = recent.findIndex((kept) => kept.at >= since);
	const fresh = first < 0 ? [] : recent.slice(first);

	return [...fresh, added].slice(-MOST_FRAMES);
}

/**
 * The Lua API calls made while a frame was being drawn: after the frame before it and up to its own.
 * @param recent The recent frames, oldest first.
 * @param index The frame.
 * @param entries Core's recorded activity.
 * @returns The calls.
 */
export function callsOfFrame(
	recent: RecentFrame[],
	index: number,
	entries: ActivityEntry[],
): ApiCall[] {
	const through = recent[index]?.frame.activity ?? 0;
	const after = index > 0 ? (recent[index - 1]?.frame.activity ?? 0) : through;

	return entries.filter(
		(entry): entry is ApiCall =>
			entry.kind === 'call' && entry.id > after && entry.id <= through,
	);
}

/**
 * How long before the newest frame a frame was drawn, for the scrubber's label.
 * @param recent The recent frames.
 * @param index The frame.
 * @returns Seconds as text, such as `-2.4 s`.
 */
export function frameAge(recent: RecentFrame[], index: number): string {
	const newest = recent.at(-1)?.at ?? 0;
	const age = (newest - (recent[index]?.at ?? newest)) / 1000;

	return age === 0 ? 'now' : `-${age.toFixed(1)} s`;
}
