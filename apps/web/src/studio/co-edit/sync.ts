import type { PluginFiles } from '~/studio/workspace/plugin-files';

import { SharedFiles } from './shared-files';
import type { Wire } from './wire';

export type CoEditing = { stop(): void };

export type CoEditOptions = {
	apply: (files: PluginFiles) => void;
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
	const unsubscribe = shared.onEdit((bytes) => wire.send(bytes));
	let stopped = false;

	function stop() {
		if (stopped) {
			return;
		}

		stopped = true;
		unsubscribe();
		wire.onBytes(() => undefined);
		wire.channel.close();
		options.ended();
	}

	wire.channel.addEventListener('close', stop);
	wire.onBytes((bytes) => {
		shared.take(bytes);
		options.apply(shared.read());
	});

	return { stop };
}
