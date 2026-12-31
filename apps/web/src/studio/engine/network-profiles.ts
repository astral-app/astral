import type { Network } from './rust/phone-simulator-connection.gen';

export type NetworkName = Network;

/** What each connection is called; `crates/phone/src/requests.rs` has their speeds and losses. */
export const NETWORK_LABELS: Record<NetworkName, string> = {
	online: 'Online',
	wifi: 'Busy Wi-Fi',
	lte: 'LTE',
	'3g': '3G',
	slow: 'Slow',
	edge: 'Edge',
	lossy: 'Lossy (20% dropped)',
	unsteady: 'Unsteady (some answers lost)',
	offline: 'Offline',
};

/**
 * Whether a name is one of the connections.
 * @param name The name to check.
 * @returns True for a known connection.
 */
export function isNetworkName(name: string): name is NetworkName {
	return Object.hasOwn(NETWORK_LABELS, name);
}
