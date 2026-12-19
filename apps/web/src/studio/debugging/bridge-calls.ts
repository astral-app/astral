export type BridgeCall = { id: number; method: string; detail: string; reply: string };

const KEPT_CALLS = 500;

/**
 * Adds newly fetched bridge calls to the ones already shown, keeping the newest.
 * @param known The calls shown so far, oldest first.
 * @param fetched Calls the phone returned since the last one known.
 * @returns The calls to show, oldest first.
 */
export function joinCalls(known: BridgeCall[], fetched: BridgeCall[]): BridgeCall[] {
	const last = known.at(-1)?.id ?? 0;
	const fresh = fetched.filter((call) => call.id > last);

	return [...known, ...fresh].slice(-KEPT_CALLS);
}

/**
 * The calls whose method or detail mentions the filter, case ignored.
 * @param calls The calls.
 * @param filter What to look for; empty keeps every call.
 * @returns The matching calls.
 */
export function matchingCalls(calls: BridgeCall[], filter: string): BridgeCall[] {
	const wanted = filter.trim().toLowerCase();

	return wanted
		? calls.filter((call) => `${call.method} ${call.detail}`.toLowerCase().includes(wanted))
		: calls;
}
