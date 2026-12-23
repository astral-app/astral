import type { Network } from './rust/phone-simulator.gen';

export type NetworkProfile = {
	label: string;
	latencyMs: number;
	kilobitsPerSecond: number;
	loss: number;
};

export const NETWORK_PROFILES = {
	online: { label: 'Online', latencyMs: 0, kilobitsPerSecond: 0, loss: 0 },
	wifi: { label: 'Busy Wi-Fi', latencyMs: 40, kilobitsPerSecond: 20_000, loss: 0.01 },
	lte: { label: 'LTE', latencyMs: 70, kilobitsPerSecond: 12_000, loss: 0 },
	'3g': { label: '3G', latencyMs: 300, kilobitsPerSecond: 750, loss: 0 },
	slow: { label: 'Slow', latencyMs: 1500, kilobitsPerSecond: 0, loss: 0 },
	edge: { label: 'Edge', latencyMs: 850, kilobitsPerSecond: 60, loss: 0 },
	lossy: { label: 'Lossy (20% dropped)', latencyMs: 150, kilobitsPerSecond: 2_000, loss: 0.2 },
	offline: { label: 'Offline', latencyMs: 0, kilobitsPerSecond: 0, loss: 1 },
} satisfies Record<string, NetworkProfile>;

export type NetworkName = keyof typeof NETWORK_PROFILES;

/**
 * Names a profile the way the phone engine knows it: the page itself shapes the connections between slow and offline.
 * @param name The profile.
 * @returns The engine's state for it.
 */
export function engineNetwork(name: NetworkName): Network {
	return name === 'slow' || name === 'offline' ? name : 'online';
}

/**
 * Whether a name is one of the network profiles.
 * @param name The name to check.
 * @returns True for a known profile.
 */
export function isNetworkName(name: string): name is NetworkName {
	return Object.hasOwn(NETWORK_PROFILES, name);
}

/**
 * How long a response of a given size takes to arrive over a profile, after its first byte.
 * @param profile The connection.
 * @param bytes The response's size.
 * @returns The transfer time in milliseconds.
 */
export function transferMs(profile: NetworkProfile, bytes: number): number {
	if (profile.kilobitsPerSecond <= 0) {
		return 0;
	}

	return Math.round((bytes * 8) / profile.kilobitsPerSecond);
}

/**
 * Whether a request is dropped on a lossy connection.
 * @param profile The connection.
 * @param roll A number from 0 up to 1, random by default.
 * @returns True when the request should fail.
 */
export function dropped(profile: NetworkProfile, roll = Math.random()): boolean {
	return roll < profile.loss;
}
