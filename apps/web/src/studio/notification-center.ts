import { cell } from './cell';

import type { JsonValue } from '~/server/sync';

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
	title: string;
	body: string;
	link: string;
	reply: NotificationReply | null;
	at: number;
};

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
 * The simulated phone's notifications: a banner while the phone is unlocked, and the lock screen's list.
 */
export class NotificationCenter {
	#posted = cell<PostedNotification[]>([]);
	#banner = cell<PostedNotification | null>(null);
	#cover = cell<Cover>(null);
	#timers = new Set<ReturnType<typeof setTimeout>>();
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
		const timer = setTimeout(
			() => {
				this.#timers.delete(timer);
				this.deliver({
					id: this.#nextId++,
					title,
					body: textOf(fields.body),
					link: textOf(fields.link),
					reply: replyOf(fields.reply),
					at: Date.now(),
				});
			},
			Math.max(0, delay),
		);

		this.#timers.add(timer);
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
		for (const timer of this.#timers) {
			clearTimeout(timer);
		}

		this.#timers.clear();
		this.#posted.set([]);
		this.#banner.set(null);
	}

	private deliver(notification: PostedNotification) {
		this.#posted.set([notification, ...this.posted]);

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
