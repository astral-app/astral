import { createSignal } from 'solid-js';

export type PerfSample = {
	fps: number;
	frameMs: number;
	worstMs: number;
	simFrames: number;
	changed: number;
};

const SLOW_FRAME_MS = 1000 / 30;

/** What the overlay outlines for a moment: everything that changed, or only what astral drew again. */
export type Flashing = 'everything' | 'astral' | null;

const [hudShown, setHudShown] = createSignal(false);
const [flashing, setFlashing] = createSignal<Flashing>(null);
const [flashedNodes, setFlashedNodes] = createSignal<ReadonlySet<number>>(new Set<number>());

export {
	/** Whether the performance overlay shows on the phone. */
	hudShown,
	/** Shows or hides the performance overlay. */
	setHudShown,
	/** Which changed nodes are outlined, if any. */
	flashing,
	/** Chooses which changed nodes to outline. */
	setFlashing,
	/** The nodes the last frame changed, outlined while flashing. */
	flashedNodes,
	/** Sets the nodes to outline. */
	setFlashedNodes,
};

/**
 * Sums up one window of frames for the overlay.
 * @param intervals The time between painted frames, in milliseconds.
 * @param seconds How long the window lasted.
 * @param simFrames How many frames the phone sent in it.
 * @param changed How many nodes those frames created, changed or removed.
 * @returns The rates and times to show.
 */
export function summarize(
	intervals: number[],
	seconds: number,
	simFrames: number,
	changed: number,
): PerfSample {
	const total = intervals.reduce((sum, interval) => sum + interval, 0);
	const rate = (count: number) => (seconds > 0 ? Math.round(count / seconds) : 0);

	return {
		fps: rate(intervals.length),
		frameMs: intervals.length > 0 ? Math.round((total / intervals.length) * 10) / 10 : 0,
		worstMs: Math.round(Math.max(0, ...intervals)),
		simFrames: rate(simFrames),
		changed: simFrames > 0 ? Math.round(changed / simFrames) : 0,
	};
}

/**
 * Whether a frame took long enough to be seen as a stutter.
 * @param milliseconds The frame's time.
 * @returns Whether it missed 30 fps.
 */
export function isSlowFrame(milliseconds: number): boolean {
	return milliseconds > SLOW_FRAME_MS;
}
