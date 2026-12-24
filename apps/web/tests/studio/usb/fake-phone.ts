import type { AdbDaemonConnection, AdbPacketData } from '@yume-chan/adb';

const CONNECT = 0x4e584e43;
const OPEN = 0x4e45504f;
const OKAY = 0x59414b4f;
const WRITE = 0x45545257;
const CLOSE = 0x45534c43;
const VERSION = 0x01000001;
const LARGEST = 1024 * 1024;
const BANNER = 'device::ro.product.model=Test;features=shell_v2,cmd,stat_v2';
const EMPTY = new Uint8Array();

type Sent = { command: number; arg0: number; arg1: number; payload: Uint8Array };

type Consumable = { tryConsume: (take: (packet: Sent) => void) => unknown };

type Service = {
	received: Uint8Array[];
	answer: (text: string) => void;
	end: () => void;
};

type Socket = { service: string; received: Uint8Array[]; waiting: Sent[]; isAcknowledged: boolean };

/** What a fake phone does when a service opens or gets more bytes. */
export type Serve = (service: string, socket: Service) => void;

/**
 * A phone's end of an adb connection, for tests. It accepts the computer at once, hands every service to a function,
 * and like Android waits for each of its packets to be acknowledged before it sends the next.
 * @param serve Answers a service, called when it opens and on each write.
 * @returns The connection.
 */
export function fakePhone(serve: Serve): AdbDaemonConnection {
	const sockets = new Map<number, Socket>();
	let send: (packet: AdbPacketData) => void = () => undefined;

	function packet(command: number, arg0: number, arg1: number, payload: Uint8Array = EMPTY) {
		setTimeout(() => send({ command, arg0, arg1, payload }));
	}

	function advance(socket: Socket) {
		const next = socket.isAcknowledged ? socket.waiting.shift() : undefined;

		if (next) {
			socket.isAcknowledged = false;
			packet(next.command, next.arg0, next.arg1, next.payload);
		}
	}

	function queue(socket: Socket, command: number, id: number, payload = EMPTY) {
		socket.waiting.push({ command, arg0: id, arg1: id, payload });
		advance(socket);
	}

	function handle(id: number) {
		const socket = sockets.get(id);

		if (socket) {
			serve(socket.service, {
				received: socket.received,
				answer: (text) => queue(socket, WRITE, id, new TextEncoder().encode(text)),
				end: () => queue(socket, CLOSE, id),
			});
		}
	}

	function take({ command, arg0, payload }: Sent) {
		const socket = sockets.get(arg0);

		if (command === CONNECT) {
			packet(CONNECT, VERSION, LARGEST, new TextEncoder().encode(BANNER));
		} else if (command === OPEN) {
			const service = new TextDecoder().decode(payload).replace(/\0$/, '');

			sockets.set(arg0, { service, received: [], waiting: [], isAcknowledged: true });
			packet(OKAY, arg0, arg0);
			handle(arg0);
		} else if (command === WRITE) {
			socket?.received.push(payload.slice());
			packet(OKAY, arg0, arg0);
			handle(arg0);
		} else if (command === OKAY && socket) {
			socket.isAcknowledged = true;
			advance(socket);
		}
	}

	return {
		readable: new ReadableStream<AdbPacketData>({
			start(controller) {
				send = (sent) => controller.enqueue(sent);
			},
		}),
		writable: new WritableStream<Consumable>({
			write: (consumable) => void consumable.tryConsume(take),
		}),
	} as unknown as AdbDaemonConnection;
}
