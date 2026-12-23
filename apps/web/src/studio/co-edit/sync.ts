import { MAIN_FILE, pluginFiles, type PluginFiles } from '~/studio/workspace/plugin-files';

const MAIN_TEXT = 'source';
const PATHS = 'files';

function sendable(bytes: Uint8Array): Uint8Array<ArrayBuffer> {
	return new Uint8Array(bytes);
}

function textName(path: string): string {
	return path === MAIN_FILE ? MAIN_TEXT : `file:${encodeURIComponent(path)}`;
}

export type CoEditing = {
	changed(files: PluginFiles): void;
	stop(): void;
};

export type CoEditOptions = {
	host: boolean;
	files: () => PluginFiles;
	apply: (files: PluginFiles) => void;
	ended: () => void;
};

function isSame(first: PluginFiles, second: PluginFiles): boolean {
	const paths = Object.keys(first);

	return (
		paths.length === Object.keys(second).length &&
		paths.every((path) => first[path] === second[path])
	);
}

/**
 * Keeps the addon's files in step with another studio over a data channel, merging both sides' edits with Loro.
 * @param channel The open channel to the other studio.
 * @param options Whether this studio started the session, how to read and replace the files, main.lua among them, and what to do when it ends.
 * @returns The session: tell it about local edits, or stop it.
 */
export async function startCoEdit(
	channel: RTCDataChannel,
	options: CoEditOptions,
): Promise<CoEditing> {
	const { LoroDoc } = await import('loro-crdt/base64');
	const doc = new LoroDoc();
	const paths = doc.getMap(PATHS);
	const textOf = (path: string) => doc.getText(textName(path));
	let ready = options.host;
	let stopped = false;

	function write(files: PluginFiles) {
		for (const [path, text] of Object.entries(files)) {
			if (path !== MAIN_FILE && !paths.get(path)) {
				paths.set(path, true);
			}

			textOf(path).update(text);
		}

		for (const path of paths.keys()) {
			if (!(path in files)) {
				paths.delete(path);
				textOf(path).update('');
			}
		}

		doc.commit();
	}

	function read(): PluginFiles {
		const others = paths.keys().map((path) => [path, textOf(path).toString()]);

		return {
			...pluginFiles(Object.fromEntries(others)),
			[MAIN_FILE]: textOf(MAIN_FILE).toString(),
		};
	}

	if (options.host) {
		write(options.files());
	}

	const unsubscribe = doc.subscribeLocalUpdates((bytes) => {
		if (channel.readyState === 'open') {
			channel.send(sendable(bytes));
		}
	});

	function received(event: MessageEvent<ArrayBuffer>) {
		doc.import(new Uint8Array(event.data));
		ready = true;

		const merged = read();

		if (!isSame(merged, options.files())) {
			options.apply(merged);
		}
	}

	function stop() {
		if (stopped) {
			return;
		}

		stopped = true;
		unsubscribe();
		channel.removeEventListener('message', received);
		channel.close();
		options.ended();
	}

	channel.addEventListener('message', received);
	channel.addEventListener('close', stop);

	if (options.host) {
		channel.send(sendable(doc.export({ mode: 'snapshot' })));
	}

	return {
		changed(next) {
			if (!ready || stopped || isSame(next, read())) {
				return;
			}

			write(next);
		},
		stop,
	};
}
