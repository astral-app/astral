import type { DeviceLogEntry } from './device-log';

type StreamInfo = { url: string; certificate_hash: string };

export async function openLogStream(
	bridge: string,
	since: number,
	onEntries: (entries: DeviceLogEntry[]) => void,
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
		const transport = new WebTransport(`${info.url}/logs?since=${since}`, {
			serverCertificateHashes: [{ algorithm: 'sha-256', value: hash }],
		});

		await transport.ready;
		void readBatches(transport, onEntries);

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
