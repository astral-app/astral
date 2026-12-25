import type { Job } from '../engine/rust/studio-bridge-jobs.gen';

import { joined, readAll, type Dial } from './wire';

/** The port astral's development server listens on, on the phone. */
export const DEV_PORT = 9324;

const HEAD_END = '\r\n\r\n';

/** What the phone's development server answered. */
export type Reply = { status: number; body: string };

/**
 * Writes a job as an HTTP request to astral's development server.
 * @param job The job.
 * @param pairing The pairing code Developer mode shows.
 * @returns The request's bytes.
 */
export function requestBytes(job: Job, pairing: string): Uint8Array<ArrayBuffer> {
	const body = new TextEncoder().encode(job.body ?? '');
	const query = new URLSearchParams(job.query ?? {}).toString();
	const head = [
		`${job.method} ${job.route}${query ? `?${query}` : ''} HTTP/1.1`,
		`Host: 127.0.0.1:${DEV_PORT}`,
		`X-Astral-Pairing: ${pairing}`,
		'Content-Type: application/json',
		`Content-Length: ${body.length}`,
		'Connection: close',
	].join('\r\n');

	return joined([new TextEncoder().encode(head + HEAD_END), body]);
}

/**
 * Reads the development server's answer.
 * @param bytes Everything it sent before closing.
 * @returns The status and body.
 */
export function readReply(bytes: Uint8Array): Reply {
	const text = new TextDecoder().decode(bytes);
	const end = text.indexOf(HEAD_END);
	const status = Number(/^HTTP\/1\.1 (\d{3})/.exec(text)?.[1]);

	if (end < 0 || !status) {
		throw new Error(
			"The phone closed the connection before astral's development server answered.",
		);
	}

	return { status, body: text.slice(end + HEAD_END.length) };
}

/**
 * Turns the code a person typed into the one the phone expects.
 * @param typed What they typed.
 * @returns The code, without spaces and dashes, in capitals.
 */
export function pairingCode(typed: string): string {
	return typed.replaceAll(/[\s-]/g, '').toUpperCase();
}

/**
 * Sends a job to astral's development server through the cable.
 * @param dial How to reach the phone.
 * @param job The job.
 * @param pairing The pairing code.
 * @returns The answer.
 */
export async function sendJob(dial: Dial, job: Job, pairing: string): Promise<Reply> {
	const wire = await dial(`tcp:${DEV_PORT}`).catch(() => {
		throw new Error(
			"astral's development server is not running. Open Discord with Developer mode on, then try again.",
		);
	});
	const writer = wire.writable.getWriter();
	const answered = readAll(wire.readable);

	await writer.write(requestBytes(job, pairing));

	return readReply(await answered);
}
