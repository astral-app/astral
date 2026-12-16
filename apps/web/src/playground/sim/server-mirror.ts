import { createSignal } from 'solid-js';

import { loadMirror, type MirrorSummary, type MirrorView } from '~/playground/engine/preview';

import type { CloudProfile } from '~/playground/workspace/cloud';

import { OPENED_CAPTURE } from './opened-capture';

type SentMessage = MirrorView['sent'][number];
type Mirror = {
	summary: MirrorSummary;
	channel: string;
	sent: SentMessage[];
	drafting: boolean;
	replying: string | null;
	pressed: string | null;
};

const SNAPSHOT_URL = 'https://api.astral.llc/v1/studio/server';
const SERVER_LINK = 'https://discord.com/channels/1575508337838006282';
const CHANNEL_ROW = /^navigation\.channel:(\d+)$/;
const DISCORD_EPOCH_MS = 1_420_070_400_000;
const MINUTE_MS = 60_000;
const REFRESH_MS = 5 * MINUTE_MS;
const SNOWFLAKE_SHIFT = 22n;

const [mirror, setMirror] = createSignal<Mirror | null>(null);
const [me, setMe] = createSignal<CloudProfile | null>(null);
let refresh: ReturnType<typeof setInterval> | undefined;

/**
 * The Discord id a message sent at a moment has.
 * @param at The moment in milliseconds.
 * @param sequence Tells messages of the same millisecond apart.
 * @returns The id.
 */
export function messageId(at: number, sequence: number): string {
	return ((BigInt(at - DISCORD_EPOCH_MS) << SNOWFLAKE_SHIFT) + BigInt(sequence)).toString();
}

/**
 * Puts a Discord profile on the phone in place of the captured one.
 * @param profile The signed-in profile, or null to go back to the captured one.
 */
export function showAs(profile: CloudProfile | null) {
	setMe(profile);
}

async function syncServer() {
	const response = await fetch(SNAPSHOT_URL);

	if (!response.ok) {
		throw new Error(`The server mirror answered ${response.status}`);
	}

	const summary = await loadMirror(await response.text());

	if (!summary.opening) {
		return;
	}

	const { opening } = summary;

	setMirror((current) => ({
		summary,
		channel: current?.channel ?? opening,
		sent: current?.sent ?? [],
		drafting: current?.drafting ?? false,
		replying: current?.replying ?? null,
		pressed: current?.pressed ?? null,
	}));
}

/**
 * Loads the astral server as everyone sees it and keeps it current.
 * The phone shows its captured chat until that arrives, or when it does not.
 * @returns A function that stops refreshing.
 */
export function followServer(): () => void {
	const update = () =>
		syncServer().catch((error: Error) =>
			console.warn('Failed to load the server mirror:', error.message),
		);

	void update();
	clearInterval(refresh);
	refresh = setInterval(() => {
		if (!document.hidden) {
			void update();
		}
	}, REFRESH_MS);

	return () => clearInterval(refresh);
}

/**
 * What the phone shows of the server on a captured screen.
 * @param capture The capture's name.
 * @returns The channel, the messages sent on this phone and the time, or undefined before the server has loaded.
 */
export function mirrorView(capture: string): MirrorView | undefined {
	const current = mirror();

	if (!current || capture === OPENED_CAPTURE) {
		return undefined;
	}

	return {
		me: me(),
		revision: current.summary.revision,
		channel: current.channel,
		sent: current.sent,
		drafting: current.drafting,
		replying: current.replying,
		pressed: current.pressed,
		now_ms: Math.floor(Date.now() / MINUTE_MS) * MINUTE_MS,
		offset_minutes: -new Date().getTimezoneOffset(),
	};
}

/**
 * Opens the channel behind a pressed channel row.
 * @param id The row's id.
 * @returns Whether the press ends there, because that channel has no messages to show.
 */
export function pickChannel(id: string): boolean {
	const channel = CHANNEL_ROW.exec(id)?.[1];
	const current = mirror();

	if (!channel || !current) {
		return false;
	}

	if (!current.summary.channels.some((readable) => readable.id === channel)) {
		return true;
	}

	setMirror({
		...current,
		channel,
		drafting: false,
		replying: channel === current.channel ? current.replying : null,
	});

	return false;
}

/**
 * Notes whether the composer holds text, which turns its microphone into the send button.
 * @param drafting Whether it does.
 */
export function draft(drafting: boolean) {
	const current = mirror();

	if (current && current.drafting !== drafting) {
		setMirror({ ...current, drafting });
	}
}

/**
 * Says whether the open channel takes messages.
 * @returns Whether everyone may write there.
 */
export function canWrite(): boolean {
	const current = mirror();

	return Boolean(
		current?.summary.channels.some(
			(channel) => channel.id === current.channel && channel.writable,
		),
	);
}

/**
 * Makes the next message sent on this phone a reply.
 * @param message The answered message's id, or null to stop replying.
 */
export function replyTo(message: string | null) {
	const current = mirror();

	if (current) {
		setMirror({ ...current, replying: message });
	}
}

/**
 * Notes the message whose menu opens.
 * @param message The message's id.
 */
export function holdMessage(message: string) {
	const current = mirror();

	if (current) {
		setMirror({ ...current, pressed: message });
	}
}

function textOf({ summary, sent }: Mirror, id: string): string {
	return sent.find((message) => message.id === id)?.content ?? summary.texts[id] ?? '';
}

function copy(text: string) {
	navigator.clipboard
		.writeText(text)
		.catch((error: Error) => console.warn('Failed to copy from the phone:', error.message));
}

/**
 * Does what a pressed row of the message menu says, as far as this phone can: reply, copy, and delete its own.
 * @param id The row's id.
 */
export function actOnMessage(id: string) {
	const current = mirror();
	const pressed = current?.pressed;

	if (!current || !pressed) {
		return;
	}

	switch (id) {
		case 'message.actions.reply':
			if (canWrite()) {
				replyTo(pressed);
			}

			break;
		case 'message.actions.copy_text':
			copy(textOf(current, pressed));
			break;
		case 'message.actions.copy_link':
			copy(`${SERVER_LINK}/${current.channel}/${pressed}`);
			break;
		case 'message.actions.copy_id':
			copy(pressed);
			break;
		case 'message.actions.delete':
			setMirror({
				...current,
				sent: current.sent.filter((message) => message.id !== pressed),
			});
	}
}

/**
 * Shows a message in the open channel of this phone. It never leaves the page.
 * @param content The message.
 * @returns Whether it was sent, which needs text and a channel everyone may write in.
 */
export function sendHere(content: string): boolean {
	const current = mirror();
	const text = content.trim();

	if (!current || !text || !canWrite()) {
		return false;
	}

	const message = {
		id: messageId(Date.now(), current.sent.length),
		channel: current.channel,
		content: text,
		reply: current.replying,
	};

	setMirror({ ...current, sent: [...current.sent, message], drafting: false, replying: null });

	return true;
}
