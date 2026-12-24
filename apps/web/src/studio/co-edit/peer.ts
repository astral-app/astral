import type { Answered, Offered, Paired } from '~/studio/engine/rust/service-signal.gen';
import { SIGNAL, STUN, gathered, signalled } from '~/studio/phone-channel';

const LABEL = 'astral-co-edit';
const ANSWER_POLL_MS = 1500;
const ANSWER_WAIT_MS = 10 * 60 * 1000;
const NO_CONTENT = 204;
const HEADERS = { 'Content-Type': 'text/plain' };

function opened(connection: RTCPeerConnection, channel: RTCDataChannel): Promise<RTCDataChannel> {
	channel.binaryType = 'arraybuffer';

	if (channel.readyState === 'open') {
		return Promise.resolve(channel);
	}

	return new Promise((resolve, reject) => {
		channel.addEventListener('open', () => resolve(channel));
		connection.addEventListener('connectionstatechange', () => {
			if (connection.connectionState === 'failed') {
				reject(new Error('The other studio could not be reached directly.'));
			}
		});
	});
}

async function answerOf(code: string, secret: string): Promise<string> {
	const deadline = Date.now() + ANSWER_WAIT_MS;

	while (Date.now() < deadline) {
		const response = await fetch(`${SIGNAL}/${code}/answer?secret=${secret}`);

		if (response.status !== NO_CONTENT) {
			return (await signalled<Answered>(response)).answer;
		}

		await new Promise((resolve) => setTimeout(resolve, ANSWER_POLL_MS));
	}

	throw new Error('Nobody joined within ten minutes.');
}

/**
 * Opens a co-editing session and waits for another studio to join with its code.
 * @param shown Called with the code to share while waiting.
 * @returns The open channel to the other studio.
 */
export async function hostCoEdit(shown: (code: string) => void): Promise<RTCDataChannel> {
	const connection = new RTCPeerConnection({ iceServers: [{ urls: STUN }] });
	const channel = connection.createDataChannel(LABEL, { ordered: true });

	await connection.setLocalDescription(await connection.createOffer());
	await gathered(connection);

	const { code, secret } = await signalled<Paired>(
		await fetch(SIGNAL, {
			method: 'POST',
			headers: HEADERS,
			body: JSON.stringify({ offer: JSON.stringify(connection.localDescription) }),
		}),
	);

	shown(code);
	await connection.setRemoteDescription(
		JSON.parse(await answerOf(code, secret)) as RTCSessionDescriptionInit,
	);

	return opened(connection, channel);
}

/**
 * Joins another studio's co-editing session.
 * @param code The code the other studio shows.
 * @returns The open channel to that studio.
 */
export async function joinCoEdit(code: string): Promise<RTCDataChannel> {
	const { offer } = await signalled<Offered>(
		await fetch(`${SIGNAL}/${code.trim().toUpperCase()}`),
	);
	const connection = new RTCPeerConnection({ iceServers: [{ urls: STUN }] });
	const channel = new Promise<RTCDataChannel>((resolve) => {
		connection.addEventListener('datachannel', (event) => resolve(event.channel));
	});

	await connection.setRemoteDescription(JSON.parse(offer) as RTCSessionDescriptionInit);
	await connection.setLocalDescription(await connection.createAnswer());
	await gathered(connection);
	await signalled<object>(
		await fetch(`${SIGNAL}/${code.trim().toUpperCase()}`, {
			method: 'PUT',
			headers: HEADERS,
			body: JSON.stringify({ answer: JSON.stringify(connection.localDescription) }),
		}),
	);

	return opened(connection, await channel);
}
