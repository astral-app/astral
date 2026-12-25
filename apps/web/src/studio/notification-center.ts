import { cell } from './cell';
import { phoneNow } from './sim/phone-clock';

import type { JsonValue } from '~/json';

export type NotificationReply = {
	plugin: string;
	channel: string;
	message: string;
	title: string;
	placeholder: string;
	send: string;
};

export type Cover = 'locked' | 'shade' | 'home' | null;

export type PostedNotification = {
	id: number;
	name: string;
	group: string;
	title: string;
	body: string;
	link: string;
	image: string;
	sender: string;
	reply: NotificationReply | null;
	at: number;
};

export type NotificationStack = { key: string; notifications: PostedNotification[] };

type Named = Pick<PostedNotification, 'name' | 'group'>;

const BANNER_MS = 5000;

function textOf(value: JsonValue | undefined): string {
	return typeof value === 'string' ? value : '';
}

function replyOf(value: JsonValue | undefined): NotificationReply | null {
	if (!value || typeof value !== 'object' || Array.isArray(value)) {
		return null;
	}

	return {
		plugin: textOf(value.plugin),
		channel: textOf(value.channel_id),
		message: textOf(value.message_id),
		title: textOf(value.title) || 'Reply',
		placeholder: textOf(value.placeholder),
		send: textOf(value.send) || 'Send',
	};
}

/**
 * Puts notifications of the same group on one stack, as the lock screen does.
 * @param posted The notifications, newest first.
 * @returns The stacks, the one with the newest notification first.
 */
export function stacksOf(posted: PostedNotification[]): NotificationStack[] {
	const stacks = new Map<string, PostedNotification[]>();

	for (const notification of posted) {
		const key = notification.group || `alone:${notification.id}`;

		stacks.set(key, [...(stacks.get(key) ?? []), notification]);
	}

	return [...stacks].map(([key, notifications]) => ({ key, notifications }));
}

/**
 * The simulated phone's notifications: a banner while the phone is unlocked, and the lock screen's list.
 */
export class NotificationCenter {
	#posted = cell<PostedNotification[]>([]);
	#banner = cell<PostedNotification | null>(null);
	#cover = cell<Cover>(null);
	#timers = new Map<ReturnType<typeof setTimeout>, Named>();
	#nextId = 1;

	/** @returns The notifications not yet opened or cleared, newest first. */
	get posted(): PostedNotification[] {
		return this.#posted.get();
	}

	/** @returns The notification showing as a banner, if any. */
	get banner(): PostedNotification | null {
		return this.#banner.get();
	}

	/** @returns Whether the phone shows its lock screen. */
	get locked(): boolean {
		return this.cover === 'locked';
	}

	/** @returns What the system draws over the app: the lock screen, the notification shade, the home screen, or nothing. */
	get cover(): Cover {
		return this.#cover.get();
	}

	/**
	 * Schedules what `astral.ui.notify` asked for.
	 * @param title The notification's title.
	 * @param payload The body, link and reply the core sent.
	 * @param delay Milliseconds until it is delivered.
	 */
	schedule(title: string, payload: JsonValue | undefined, delay: number) {
		const fields =
			payload && typeof payload === 'object' && !Array.isArray(payload) ? payload : {};
		const scheduled = { name: textOf(fields.id), group: textOf(fields.group) };

		if (fields.repeated === true) {
			return;
		}

		const timer = setTimeout(
			() => {
				this.#timers.delete(timer);
				this.deliver({
					id: this.#nextId++,
					name: textOf(fields.id),
					group: textOf(fields.group),
					title,
					body: textOf(fields.body),
					link: textOf(fields.link),
					image: textOf(fields.image),
					sender: textOf(fields.sender),
					reply: replyOf(fields.reply),
					at: phoneNow(),
				});
			},
			Math.max(0, delay),
		);

		this.#timers.set(timer, scheduled);
	}

	/**
	 * Takes away what `astral.ui.dismiss_notifications` named, delivered or still scheduled.
	 * @param spec The prefix of the addon's names, and the id or group asked for.
	 */
	dismiss(spec: JsonValue | undefined) {
		const fields = spec && typeof spec === 'object' && !Array.isArray(spec) ? spec : {};
		const prefix = textOf(fields.prefix);
		const id = textOf(fields.id);
		const group = textOf(fields.group);
		const covers = (notice: Named) =>
			prefix !== '' &&
			notice.name.startsWith(prefix) &&
			(!id || notice.name === id) &&
			(!group || notice.group === group);

		for (const [timer, scheduled] of this.#timers) {
			if (covers(scheduled)) {
				clearTimeout(timer);
				this.#timers.delete(timer);
			}
		}

		for (const notice of this.posted.filter(covers)) {
			this.remove(notice.id);
		}
	}

	/**
	 * Covers the app with a system screen, or uncovers it.
	 * @param cover The system screen, or null for the app.
	 */
	show(cover: Cover) {
		this.#cover.set(cover);
		this.#banner.set(null);
	}

	/**
	 * Removes a notification, as opening or swiping it away does.
	 * @param id The notification's id.
	 */
	remove(id: number) {
		this.#posted.set(this.posted.filter((posted) => posted.id !== id));

		if (this.banner?.id === id) {
			this.#banner.set(null);
		}
	}

	/** Drops every notification, delivered or still scheduled. */
	clear() {
		for (const timer of this.#timers.keys()) {
			clearTimeout(timer);
		}

		this.#timers.clear();
		this.#posted.set([]);
		this.#banner.set(null);
	}

	private deliver(notification: PostedNotification) {
		const others = this.posted.filter(
			(posted) => !notification.name || posted.name !== notification.name,
		);

		this.#posted.set([notification, ...others]);

		if (this.cover === 'locked' || this.cover === 'shade') {
			return;
		}

		this.#banner.set(notification);
		setTimeout(() => {
			if (this.banner?.id === notification.id) {
				this.#banner.set(null);
			}
		}, BANNER_MS);
	}
}
