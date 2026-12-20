import type { DeviceLogEntry } from './device-log';

type StreamInfo = { url: string; certificate_hash: string };

/**
 * Streams the paired phone's log over WebTransport as it grows.
 * @param bridge The dev bridge's HTTP address.
 * @param since The last log id already shown.
 * @param onEntries Called with each new batch.
 * @returns The session, or undefined when WebTransport is unavailable.
 */
export async function openLogStream(
	bridge: string,
	since: number,
	onEntries: (entries: DeviceLogEntry[]) => void,
): Promise<WebTransport | undefined> {
	if (typeof WebTransport === 'undefined') {
		return undefined;
	}

	const transport = await connectBridge(bridge, `/logs?since=${since}`);

	if (transport) {
		void readBatches(transport, onEntries);
	}

	return transport;
}

/**
 * Opens a WebTransport session to the dev bridge, trusting its short-lived self-signed certificate.
 * @param bridge The bridge's HTTP address, which names the WebTransport endpoint.
 * @param path The session's route and query.
 * @returns The ready session, or undefined when the browser or bridge has no WebTransport.
 */
export async function connectBridge(
	bridge: string,
	path: string,
): Promise<WebTransport | undefined> {
	if (typeof WebTransport === 'undefined') {
		return undefined;
	}

	try {
		const response = await fetch(`${bridge}/webtransport`);

		if (!response.ok) {
			return undefined;
		}

		const info = (await response.json()) as StreamInfo;
		const hash = Uint8Array.from(atob(info.certificate_hash), (character) =>
			character.charCodeAt(0),
		);
		const transport = new WebTransport(`${info.url}${path}`, {
			serverCertificateHashes: [{ algorithm: 'sha-256', value: hash }],
		});

		await transport.ready;

		return transport;
	} catch {
		return undefined;
	}
}

async function readBatches(
	transport: WebTransport,
	onEntries: (entries: DeviceLogEntry[]) => void,
) {
	try {
		const streams = transport.incomingUnidirectionalStreams.getReader();
		const { value: stream } = await streams.read();

		if (!stream) {
			return;
		}

		const text = stream.pipeThrough(new TextDecoderStream()).getReader();
		let pending = '';

		for (;;) {
			const { value, done } = await text.read();

			if (done) {
				return;
			}

			const lines = (pending + value).split('\n');
			pending = lines.pop() ?? '';

			for (const line of lines.filter(Boolean)) {
				onEntries(JSON.parse(line) as DeviceLogEntry[]);
			}
		}
	} catch {
		transport.close();
	}
}
