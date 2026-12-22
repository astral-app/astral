const TEXT = 'source';

function sendable(bytes: Uint8Array): Uint8Array<ArrayBuffer> {
	return new Uint8Array(bytes);
}

export type CoEditing = {
	changed(text: string): void;
	stop(): void;
};

export type CoEditOptions = {
	host: boolean;
	source: () => string;
	apply: (text: string) => void;
	ended: () => void;
};

/**
 * Keeps the addon's source in step with another studio over a data channel, merging both sides' edits with Loro.
 * @param channel The open channel to the other studio.
 * @param options Whether this studio started the session, how to read and replace the source, and what to do when it ends.
 * @returns The session: tell it about local edits, or stop it.
 */
export async function startCoEdit(
	channel: RTCDataChannel,
	options: CoEditOptions,
): Promise<CoEditing> {
	const { LoroDoc } = await import('loro-crdt/base64');
	const doc = new LoroDoc();
	const text = doc.getText(TEXT);
	let ready = options.host;
	let stopped = false;

	if (options.host) {
		text.insert(0, options.source());
		doc.commit();
	}

	const unsubscribe = doc.subscribeLocalUpdates((bytes) => {
		if (channel.readyState === 'open') {
			channel.send(sendable(bytes));
		}
	});

	function received(event: MessageEvent<ArrayBuffer>) {
		doc.import(new Uint8Array(event.data));
		ready = true;

		const merged = text.toString();

		if (merged !== options.source()) {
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
			if (!ready || stopped || next === text.toString()) {
				return;
			}

			text.update(next);
			doc.commit();
		},
		stop,
	};
}
