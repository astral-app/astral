import { connectBridge } from './log-stream';

type PushReply = { ok: boolean; reply?: string; error?: string };

export class DevStream {
	readonly #transport: WebTransport;

	private constructor(transport: WebTransport) {
		this.#transport = transport;
	}

	static async open(bridge: string): Promise<DevStream | undefined> {
		const transport = await connectBridge(bridge, '/dev');

		return transport && new DevStream(transport);
	}

	get closed(): Promise<WebTransportCloseInfo> {
		return this.#transport.closed;
	}

	async push(body: string): Promise<PushReply> {
		const stream = await this.#transport.createBidirectionalStream();
		const writer = stream.writable.getWriter();

		await writer.write(new TextEncoder().encode(body));
		await writer.close();

		const reply = await new Response(stream.readable).text();

		return JSON.parse(reply) as PushReply;
	}

	close() {
		this.#transport.close();
	}
}
