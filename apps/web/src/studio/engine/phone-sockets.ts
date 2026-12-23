import type { JsonObject } from '~/json';

import type { PhoneEffect } from './phone-worker';

export type SocketHappened = (request: number, happened: JsonObject, finished: boolean) => void;

const NORMAL_CLOSE = 1000;
const open = new Map<number, WebSocket>();

function binaryText(data: ArrayBuffer): string {
	return new Uint8Array(data).toBase64();
}

function start(request: number, url: string, tell: SocketHappened) {
	const socket = new WebSocket(url);
	let failed = false;

	socket.binaryType = 'arraybuffer';
	open.set(request, socket);
	socket.addEventListener('open', () => tell(request, { event: 'open' }, false));
	socket.addEventListener('message', ({ data }: MessageEvent<string | ArrayBuffer>) => {
		const message: JsonObject =
			typeof data === 'string' ? { data } : { data: binaryText(data), binary: true };

		tell(request, { event: 'message', ...message }, false);
	});
	socket.addEventListener('error', () => {
		failed = true;
	});
	socket.addEventListener('close', ({ code, reason }) => {
		open.delete(request);
		tell(
			request,
			failed
				? { event: 'error', data: 'The browser could not keep the socket open' }
				: { event: 'close', code, data: reason },
			true,
		);
	});
}

/**
 * Opens, feeds or closes a plugin's WebSocket with the browser's own.
 * @param effect What the plugin asked for.
 * @param tell Hands the plugin what its socket did.
 */
export function performSocket(effect: PhoneEffect, tell: SocketHappened) {
	const request = Number(effect.request);

	if (effect.kind === 'socket') {
		try {
			start(request, String(effect.url), tell);
		} catch (error) {
			tell(request, { event: 'error', data: String(error) }, true);
		}

		return;
	}

	const socket = open.get(request);

	if (effect.kind === 'socketClose') {
		socket?.close(NORMAL_CLOSE);
	} else if (socket?.readyState === WebSocket.OPEN) {
		const data = String(effect.data);

		socket.send(effect.binary === true ? Uint8Array.fromBase64(data) : data);
	}
}
