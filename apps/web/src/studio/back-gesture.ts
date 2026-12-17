import type { PhonePlatform } from './session';

export type BackEdge = 'left' | 'right';
export type Point = { x: number; y: number };

const EDGE_WIDTH = 20;
const COMMIT_DISTANCE = 72;

/**
 * Says which screen edge a touch starts a back swipe from: the left edge on iOS, either edge on Android.
 * @param x The touch's distance from the screen's left edge.
 * @param width The screen's width.
 * @param platform The simulated platform.
 * @returns The edge, or undefined when the touch starts away from one.
 */
export function backEdge(x: number, width: number, platform: PhonePlatform): BackEdge | undefined {
	if (x <= EDGE_WIDTH) {
		return 'left';
	}

	return platform === 'android' && x >= width - EDGE_WIDTH ? 'right' : undefined;
}

/**
 * Measures how far a back swipe has gone toward going back.
 * @param edge The edge the swipe started from.
 * @param start Where the swipe started.
 * @param point Where the touch is now.
 * @returns 0 to 1, where 1 goes back on release; 0 for a mostly vertical drag.
 */
export function backProgress(edge: BackEdge, start: Point, point: Point): number {
	const inward = edge === 'left' ? point.x - start.x : start.x - point.x;

	if (inward <= 0 || Math.abs(point.y - start.y) > inward) {
		return 0;
	}

	return Math.min(1, inward / COMMIT_DISTANCE);
}
