import type { GatewayDispatch } from './sim/gateway';
import { parseGatewayFixture } from './sim/gateway-fixture';

export type RecordedPress = { after: number; identifier: string };

export type RealSession = { dispatches: GatewayDispatch[]; presses: RecordedPress[] };

export type ReplayStep =
	| { after: number; kind: 'gateway'; dispatch: GatewayDispatch }
	| { after: number; kind: 'press'; identifier: string };

/**
 * Reads the presses the phone logged while it recorded, keeping those it timed.
 * @param value The phone's `/presses` reply.
 * @returns The timed presses in order.
 */
export function timedPresses(value: unknown): RecordedPress[] {
	const presses =
		typeof value === 'object' && value !== null
			? (value as { presses?: unknown }).presses
			: undefined;

	if (!Array.isArray(presses)) {
		return [];
	}

	return presses
		.filter(
			(press): press is RecordedPress =>
				typeof press === 'object' &&
				press !== null &&
				typeof (press as RecordedPress).after === 'number' &&
				typeof (press as RecordedPress).identifier === 'string',
		)
		.map(({ after, identifier }) => ({ after, identifier }))
		.toSorted((left, right) => left.after - right.after);
}

/**
 * Joins what the phone recorded into one session.
 * @param gateway The phone's gateway recording, as `/gateway/record` returns it.
 * @param presses The phone's `/presses` reply.
 * @returns The session, or undefined when nothing was recorded.
 */
export function realSession(gateway: unknown, presses: unknown): RealSession | undefined {
	const dispatches = parseGatewayFixture(JSON.stringify(gateway)) ?? [];
	const timed = timedPresses(presses);

	return dispatches.length + timed.length > 0 ? { dispatches, presses: timed } : undefined;
}

/**
 * Puts a session's dispatches and presses on one timeline.
 * @param session The recorded session.
 * @returns Every step in the order it happened; a dispatch goes before a press at the same moment.
 */
export function replaySteps(session: RealSession): ReplayStep[] {
	const steps: ReplayStep[] = [
		...session.dispatches.map((dispatch) => ({
			after: dispatch.after,
			kind: 'gateway' as const,
			dispatch,
		})),
		...session.presses.map(({ after, identifier }) => ({
			after,
			kind: 'press' as const,
			identifier,
		})),
	];

	return steps.toSorted(
		(left, right) => left.after - right.after || (left.kind === 'gateway' ? -1 : 1),
	);
}
