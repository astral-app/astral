import './lock-screen.css';

import { For, Show, createSignal, onCleanup } from 'solid-js';

import type { PostedNotification } from '~/studio/notification-center';
import type { PhoneControl } from '~/studio/phone-control';

import { createGlassRef } from './liquid-glass';
import { phoneNow } from './phone-clock';

const TICK_MS = 1000;
const TIME = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' });
const DATE = new Intl.DateTimeFormat(undefined, { weekday: 'long', month: 'long', day: 'numeric' });
const AGE = new Intl.RelativeTimeFormat(undefined, { numeric: 'auto', style: 'short' });
const MINUTE_MS = 60_000;

function useNow(): () => number {
	const [now, setNow] = createSignal(phoneNow());
	const timer = setInterval(() => setNow(phoneNow()), TICK_MS);

	onCleanup(() => clearInterval(timer));

	return now;
}

function ageOf(at: number): string {
	const minutes = Math.round((at - Date.now()) / MINUTE_MS);

	return minutes === 0 ? 'now' : AGE.format(minutes, 'minute');
}

function NotificationCard(props: {
	notification: PostedNotification;
	control: PhoneControl;
	banner?: boolean;
}) {
	const [replying, setReplying] = createSignal(false);
	const glassRef = createGlassRef();
	const [text, setText] = createSignal('');

	function send(event: SubmitEvent) {
		event.preventDefault();
		props.control.replyToNotification(props.notification, text());
	}

	return (
		<div
			class={['phone-notification', { banner: props.banner }]}
			ref={(element) => props.banner && glassRef(element)}
			data-glass={props.banner ? '' : undefined}
		>
			<button
				type='button'
				class='phone-notification-open'
				onClick={() => props.control.openNotification(props.notification)}
			>
				<span class='phone-notification-app'>
					<span class='phone-notification-icon' />
					Discord
					<span class='phone-notification-age'>{ageOf(props.notification.at)}</span>
				</span>
				<span class='phone-notification-title'>{props.notification.title}</span>
				<Show when={props.notification.body}>
					<span class='phone-notification-body'>{props.notification.body}</span>
				</Show>
				<Show when={props.notification.image}>
					{(image) => <img class='phone-notification-picture' src={image()} alt='' />}
				</Show>
			</button>
			<Show when={props.notification.reply}>
				{(reply) => (
					<Show
						when={replying()}
						fallback={
							<button
								type='button'
								class='phone-notification-action'
								onClick={() => setReplying(true)}
							>
								{reply().title}
							</button>
						}
					>
						<form class='phone-notification-reply' onSubmit={send}>
							<input
								class='phone-notification-input'
								placeholder={reply().placeholder}
								value={text()}
								onInput={(event) => setText(event.currentTarget.value)}
								ref={(input) => queueMicrotask(() => input.focus())}
							/>
							<button type='submit' class='phone-notification-send'>
								{reply().send}
							</button>
						</form>
					</Show>
				)}
			</Show>
		</div>
	);
}

/**
 * The banner a notification shows while the phone is unlocked.
 * @param props The phone.
 * @returns The banner, or nothing.
 */
export function NotificationBanner(props: { control: PhoneControl }) {
	return (
		<Show when={!props.control.notifications.locked && props.control.notifications.banner}>
			{(banner) => (
				<div class='phone-banner-slot'>
					<NotificationCard notification={banner()} control={props.control} banner />
				</div>
			)}
		</Show>
	);
}

const EDGE_TRAVEL = 60;

type EdgeDrag = { pointer: number; y: number };

function SystemEdge(props: { edge: 'top' | 'bottom'; onSwipe: () => void }) {
	let drag: EdgeDrag | null = null;

	return (
		<div
			class={`phone-edge ${props.edge}`}
			onPointerDown={(event) => {
				event.currentTarget.setPointerCapture(event.pointerId);
				drag = { pointer: event.pointerId, y: event.clientY };
			}}
			onPointerUp={(event) => {
				const travel =
					drag && drag.pointer === event.pointerId ? event.clientY - drag.y : 0;
				const inward = props.edge === 'top' ? travel : -travel;

				drag = null;

				if (inward > EDGE_TRAVEL) {
					props.onSwipe();
				}
			}}
			onPointerCancel={() => {
				drag = null;
			}}
		/>
	);
}

/**
 * The strips along the screen's top and bottom edges that take the system's swipes: down from the top for the
 * notification shade, up from the bottom to go home, unlock or close the shade.
 * @param props The phone.
 * @returns The strips.
 */
export function SystemEdges(props: { control: PhoneControl }) {
	const swipeUp = () => {
		const cover = props.control.notifications.cover;

		props.control.cover(cover === null ? 'home' : cover === 'home' ? 'home' : null);
	};

	return (
		<>
			<Show when={props.control.notifications.cover === null}>
				<SystemEdge edge='top' onSwipe={() => props.control.cover('shade')} />
			</Show>
			<SystemEdge edge='bottom' onSwipe={swipeUp} />
		</>
	);
}

/**
 * The home screen Discord goes to when swiped away; its icon brings Discord back.
 * @param props The phone.
 * @returns The home screen, or nothing.
 */
export function HomeScreen(props: { control: PhoneControl }) {
	return (
		<Show when={props.control.notifications.cover === 'home'}>
			<div class='phone-lock phone-home'>
				<button
					type='button'
					class='phone-home-app'
					onClick={() => props.control.cover(null)}
				>
					<span class='phone-home-icon'>
						<Show when={props.control.notifications.posted.length > 0}>
							<span class='phone-home-badge'>
								{props.control.notifications.posted.length}
							</span>
						</Show>
					</span>
					Discord
				</button>
			</div>
		</Show>
	);
}

/**
 * The lock screen and the notification shade: the time, the date, the notifications not yet opened, and a swipe
 * up to unlock or close.
 * @param props The phone.
 * @returns The lock screen or shade, or nothing.
 */
export function LockScreen(props: { control: PhoneControl }) {
	const now = useNow();
	const center = () => props.control.notifications;

	return (
		<Show when={center().cover === 'locked' || center().cover === 'shade'}>
			<div class={['phone-lock', { shade: center().cover === 'shade' }]}>
				<div class='phone-lock-date'>{DATE.format(now())}</div>
				<div class='phone-lock-time'>{TIME.format(now())}</div>
				<div class='phone-lock-list'>
					<For each={center().posted}>
						{(notification) => (
							<NotificationCard notification={notification} control={props.control} />
						)}
					</For>
				</div>
				<button
					type='button'
					class='phone-lock-unlock'
					onClick={() => props.control.cover(null)}
				>
					{center().cover === 'shade' ? 'Swipe up to close' : 'Swipe up to open'}
				</button>
			</div>
		</Show>
	);
}
