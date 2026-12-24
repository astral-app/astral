import type { JsonObject } from '~/json';

import { OFFLINE } from './phone-http';
import type { PhoneEffect } from './phone-worker';

export type SocketHappened = (request: number, happened: JsonObject, finished: boolean) => void;

type Open = { socket: WebSocket; cut: () => void };

const NORMAL_CLOSE = 1000;
const open = new Map<number, Open>();

function binaryText(data: ArrayBuffer): string {
	return new Uint8Array(data).toBase64();
}

function refuse(request: number, tell: SocketHappened) {
	setTimeout(() => tell(request, { event: 'error', data: OFFLINE }, true));
}

function start(request: number, url: string, tell: SocketHappened) {
	const socket = new WebSocket(url);
	const listening = new AbortController();
	const { signal } = listening;
	let failed = false;

	function cut() {
		listening.abort();
		socket.close();
		refuse(request, tell);
	}

	socket.binaryType = 'arraybuffer';
	open.set(request, { socket, cut });
	socket.addEventListener('open', () => tell(request, { event: 'open' }, false), { signal });
	socket.addEventListener(
		'message',
		({ data }: MessageEvent<string | ArrayBuffer>) => {
			const message: JsonObject =
				typeof data === 'string' ? { data } : { data: binaryText(data), binary: true };

			tell(request, { event: 'message', ...message }, false);
		},
		{ signal },
	);
	socket.addEventListener(
		'error',
		() => {
			failed = true;
		},
		{ signal },
	);
	socket.addEventListener(
		'close',
		({ code, reason }) => {
			open.delete(request);
			tell(
				request,
				failed
					? { event: 'error', data: 'The browser could not keep the socket open' }
					: { event: 'close', code, data: reason },
				true,
			);
		},
		{ signal },
	);
}

/**
 * Opens, feeds or closes a plugin's WebSocket with the browser's own.
 * @param effect What the plugin asked for.
 * @param offline Whether the phone has no connection, so no socket may open.
 * @param tell Hands the plugin what its socket did.
 */
export function performSocket(effect: PhoneEffect, offline: boolean, tell: SocketHappened) {
	const request = Number(effect.request);

	if (effect.kind === 'socket') {
		if (offline) {
			refuse(request, tell);

			return;
		}

		try {
			start(request, String(effect.url), tell);
		} catch (error) {
			tell(request, { event: 'error', data: String(error) }, true);
		}

		return;
	}

	const socket = open.get(request)?.socket;

	if (effect.kind === 'socketClose') {
		socket?.close(NORMAL_CLOSE);
	} else if (socket?.readyState === WebSocket.OPEN) {
		const data = String(effect.data);

		socket.send(effect.binary === true ? Uint8Array.fromBase64(data) : data);
	}
}

/** Ends every open socket the way a phone that loses its connection does. */
export function cutSockets() {
	const cuts = [...open.values()];

	open.clear();
	cuts.forEach(({ cut }) => cut());
}
