import type { AddonFile } from '~/studio/workspace/addon-files';
import type { PluginFiles } from '~/studio/workspace/plugin-files';

import { SharedFiles } from './shared-files';
import type { Wire } from './wire';

export type CoEditing = { stop(): void };

export type CoEditOptions = {
	apply: (files: PluginFiles, media: AddonFile[]) => void;
	/** Hears when the other studio got lost, and when it is back. */
	lost?: (lost: boolean) => void;
	ended: () => void;
};

/**
 * Sends the plugin to a studio that just joined.
 * @param wire The channel to it.
 * @param shared The plugin's files.
 */
export function offerFiles(wire: Wire, shared: SharedFiles) {
	wire.send(shared.snapshot());
}

/**
 * Waits for the plugin of the studio this one joined.
 * @param wire The channel to it.
 * @returns The plugin's files.
 */
export async function takeFiles(wire: Wire): Promise<SharedFiles> {
	return SharedFiles.from(await wire.next());
}

/**
 * Keeps a plugin's files in step with another studio, merging both sides' edits.
 * @param wire The channel to it.
 * @param shared The files both studios already have.
 * @param options How to show the other studio's edits, and what to do when the session ends.
 * @returns The session, to stop it.
 */
export function startCoEdit(wire: Wire, shared: SharedFiles, options: CoEditOptions): CoEditing {
	let current = wire;
	let stopped = false;
	const unsubscribe = shared.onEdit((bytes) => current.send(bytes));
	const leave = () => current.leave();

	function stop() {
		if (stopped) {
			return;
		}

		stopped = true;
		unsubscribe();
		globalThis.removeEventListener?.('pagehide', leave);
		current.onBytes(() => undefined);
		current.leave();
		options.ended();
	}

	async function resume(reconnect: () => Promise<Wire>) {
		options.lost?.(true);

		try {
			const next = await reconnect();

			if (stopped) {
				next.leave();
				return;
			}

			follow(next);
			next.send(shared.sinceStart());
			options.lost?.(false);
		} catch {
			stop();
		}
	}

	function follow(next: Wire) {
		current = next;
		next.onBytes((bytes) => {
			shared.take(bytes);
			options.apply(shared.read(), shared.readMedia());
		});
		next.onGone((left) => {
			if (stopped) {
				return;
			}

			if (left || !next.reconnect) {
				stop();
			} else {
				void resume(next.reconnect);
			}
		});
	}

	globalThis.addEventListener?.('pagehide', leave);
	follow(wire);

	return { stop };
}
