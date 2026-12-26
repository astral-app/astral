import type { Answered, Offered, Paired } from '~/studio/engine/rust/service-signal.gen';
import { Wire } from './wire';
import { SIGNAL, STUN, gathered, signalled } from '~/studio/phone-channel';

const LABEL = 'astral-co-edit';
const ANSWER_POLL_MS = 1500;
const ANSWER_WAIT_MS = 10 * 60 * 1000;
const NO_CONTENT = 204;
const NOT_FOUND = 404;
const OFFER_POLL_MS = 3000;
const REOPEN_WAIT_MS = 30_000;
const RECONNECT_WAIT_MS = 5 * 60 * 1000;
const CODE_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
const MEETING_CODE_LENGTH = 26;
const HEADERS = { 'Content-Type': 'text/plain' };

const TOO_SLOW = 'The other studio did not come back.';

type Description = RTCSessionDescriptionInit;

function pause(milliseconds: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

function connectionToPeer(): RTCPeerConnection {
	return new RTCPeerConnection({ iceServers: [{ urls: STUN }] });
}

/** Resolves once the wire is open, and gives it up when its connection fails later. */
function opened(
	connection: RTCPeerConnection,
	wire: Wire,
	patience = ANSWER_WAIT_MS,
): Promise<Wire> {
	const { channel } = wire;

	return new Promise((resolve, reject) => {
		const timer = setTimeout(() => fail(TOO_SLOW), patience);
		const done = () => {
			clearTimeout(timer);
			resolve(wire);
		};

		function fail(reason: string) {
			clearTimeout(timer);
			wire.lose();
			connection.close();
			reject(new Error(reason));
		}

		connection.addEventListener('connectionstatechange', () => {
			if (connection.connectionState === 'failed') {
				fail('The other studio could not be reached directly.');
			}
		});

		if (channel.readyState === 'open') {
			done();
		} else {
			channel.addEventListener('open', done, { once: true });
		}
	});
}

/** The code only these two studios can work out, to find each other again after the connection drops. */
async function meetingCode(offer: string, answer: string): Promise<string> {
	const text = new TextEncoder().encode(`${offer}\n${answer}`);
	const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', text));

	return Array.from(
		digest.subarray(0, MEETING_CODE_LENGTH),
		(byte) => CODE_ALPHABET[byte % CODE_ALPHABET.length],
	).join('');
}

async function answerOf({ code, secret }: Paired, patience = ANSWER_WAIT_MS): Promise<string> {
	const deadline = Date.now() + patience;

	while (Date.now() < deadline) {
		const response = await fetch(`${SIGNAL}/${code}/answer?secret=${secret}`);

		if (response.status !== NO_CONTENT) {
			return (await signalled<Answered>(response)).answer;
		}

		await pause(ANSWER_POLL_MS);
	}

	throw new Error('Nobody joined within ten minutes.');
}

async function offered(
	connection: RTCPeerConnection,
	code?: string,
): Promise<{ paired: Paired; offer: string }> {
	await connection.setLocalDescription(await connection.createOffer());
	await gathered(connection);

	const offer = JSON.stringify(connection.localDescription);
	const paired = await signalled<Paired>(
		await fetch(SIGNAL, {
			method: 'POST',
			headers: HEADERS,
			body: JSON.stringify({ offer, code }),
		}),
	);

	return { paired, offer };
}

async function answered(connection: RTCPeerConnection, code: string, offer: string) {
	await connection.setRemoteDescription(JSON.parse(offer) as Description);
	await connection.setLocalDescription(await connection.createAnswer());
	await gathered(connection);

	const answer = JSON.stringify(connection.localDescription);

	await signalled<object>(
		await fetch(`${SIGNAL}/${code}`, {
			method: 'PUT',
			headers: HEADERS,
			body: JSON.stringify({ answer }),
		}),
	);

	return answer;
}

/** Tries until one attempt works, or the other studio has been away for too long. */
async function untilBack(attempt: () => Promise<Wire | undefined>): Promise<Wire> {
	const deadline = Date.now() + RECONNECT_WAIT_MS;

	while (Date.now() < deadline) {
		const wire = await attempt().catch(() => undefined);

		if (wire) {
			return wire;
		}

		await pause(OFFER_POLL_MS);
	}

	throw new Error(TOO_SLOW);
}

function hostAgain(code: string): Promise<Wire> {
	return untilBack(async () => {
		const connection = connectionToPeer();
		const wire = new Wire(connection.createDataChannel(LABEL, { ordered: true }), () =>
			hostAgain(code),
		);

		try {
			const { paired } = await offered(connection, code);
			const answer = await answerOf(paired, REOPEN_WAIT_MS);

			await connection.setRemoteDescription(JSON.parse(answer) as Description);

			return await opened(connection, wire, REOPEN_WAIT_MS);
		} catch (failure) {
			connection.close();
			throw failure;
		}
	});
}

function wireFrom(connection: RTCPeerConnection, reconnect: () => Promise<Wire>): Promise<Wire> {
	return new Promise((resolve) => {
		connection.addEventListener('datachannel', (event) =>
			resolve(new Wire(event.channel, reconnect)),
		);
	});
}

function joinAgain(code: string): Promise<Wire> {
	return untilBack(async () => {
		const response = await fetch(`${SIGNAL}/${code}`);

		if (response.status === NOT_FOUND) {
			return undefined;
		}

		const { offer } = await signalled<Offered>(response);
		const connection = connectionToPeer();
		const wire = wireFrom(connection, () => joinAgain(code));

		await answered(connection, code, offer);

		const found = await Promise.race([wire, pause(REOPEN_WAIT_MS)]);

		if (!found) {
			connection.close();
			return undefined;
		}

		return opened(connection, found, REOPEN_WAIT_MS);
	});
}

/**
 * Opens a co-editing session and waits for another studio to join with its code.
 * @param shown Called with the code to share while waiting.
 * @returns The open wire to the other studio.
 */
export async function hostCoEdit(shown: (code: string) => void): Promise<Wire> {
	const connection = connectionToPeer();
	let meeting = Promise.resolve('');
	const wire = new Wire(connection.createDataChannel(LABEL, { ordered: true }), async () =>
		hostAgain(await meeting),
	);
	const { paired, offer } = await offered(connection);

	shown(paired.code);

	const answer = await answerOf(paired);

	meeting = meetingCode(offer, answer);
	await connection.setRemoteDescription(JSON.parse(answer) as Description);

	return opened(connection, wire);
}

/**
 * Joins another studio's co-editing session.
 * @param typed The code the other studio shows.
 * @returns The open wire to that studio.
 */
export async function joinCoEdit(typed: string): Promise<Wire> {
	const code = typed.trim().toUpperCase();
	const { offer } = await signalled<Offered>(await fetch(`${SIGNAL}/${code}`));
	const connection = connectionToPeer();
	let meeting = Promise.resolve('');
	const wire = wireFrom(connection, async () => joinAgain(await meeting));
	const answer = await answered(connection, code, offer);

	meeting = meetingCode(offer, answer);

	return opened(connection, await wire);
}
