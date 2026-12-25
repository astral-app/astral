import './lock-screen.css';

import { For, Show, createMemo, createSignal, onCleanup } from 'solid-js';

import { type PostedNotification, stacksOf } from '~/studio/notification-center';

import type { PhoneControl } from '~/studio/phone-control';

import { discordIcon, iconSource } from './icons';
import { createGlassRef } from './liquid-glass';
import { notificationAge } from './notification-age';
import { phoneNow } from './phone-clock';

const TICK_MS = 1000;
const TIME = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' });
const DATE = new Intl.DateTimeFormat(undefined, { weekday: 'long', month: 'long', day: 'numeric' });

function useNow(): () => number {
	const [now, setNow] = createSignal(phoneNow());
	const timer = setInterval(() => setNow(phoneNow()), TICK_MS);

	onCleanup(() => clearInterval(timer));

	return now;
}

function pictureOf(uri: string): string | undefined {
	return uri.startsWith('/') ? uri : (iconSource(uri) ?? discordIcon(uri));
}

function SenderPicture(props: { uri: string }) {
	return (
		<span class='phone-notification-sender'>
			<img class='phone-notification-face' src={pictureOf(props.uri)} alt='' />
			<span class='phone-notification-icon' />
		</span>
	);
}

function NotificationCard(props: {
	notification: PostedNotification;
	control: PhoneControl;
	banner?: boolean;
	onPress?: (() => void) | undefined;
}) {
	const now = useNow();
	const [replying, setReplying] = createSignal(false);
	const glassRef = createGlassRef();
	const isGlass = () => props.banner && props.control.notifications.cover === null;
	const [text, setText] = createSignal('');

	function send(event: SubmitEvent) {
		event.preventDefault();
		props.control.replyToNotification(props.notification, text());
	}

	return (
		<div
			class={['phone-notification', { banner: props.banner }]}
			ref={(element) => isGlass() && glassRef(element)}
			data-glass={isGlass() ? '' : undefined}
		>
			<button
				type='button'
				class={[
					'phone-notification-open',
					{ 'from-someone': props.notification.sender !== '' },
				]}
				onClick={() =>
					props.onPress
						? props.onPress()
						: props.control.openNotification(props.notification)
				}
			>
				<Show when={props.notification.sender}>
					{(sender) => <SenderPicture uri={sender()} />}
				</Show>
				<span class='phone-notification-app'>
					<Show when={!props.notification.sender}>
						<span class='phone-notification-icon' />
						Discord
					</Show>
					<span class='phone-notification-age'>
						{notificationAge(props.notification.at, now())}
					</span>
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

function NotificationStack(props: { notifications: PostedNotification[]; control: PhoneControl }) {
	const [open, setOpen] = createSignal(false);
	const covers = () => props.notifications.length > 1 && !open();
	const shown = () => (covers() ? props.notifications.slice(0, 1) : props.notifications);

	return (
		<div class={['phone-notification-stack', { covers: covers() }]}>
			<For each={shown()}>
				{(notification) => (
					<NotificationCard
						notification={notification}
						control={props.control}
						onPress={covers() ? () => setOpen(true) : undefined}
					/>
				)}
			</For>
			<Show when={covers()}>
				<span class='phone-notification-more'>
					{`${props.notifications.length - 1} more`}
				</span>
			</Show>
			<Show when={open() && props.notifications.length > 1}>
				<button
					type='button'
					class='phone-notification-fold'
					onClick={() => setOpen(false)}
				>
					Show less
				</button>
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
	const stacks = createMemo(() => stacksOf(center().posted));
	const keys = createMemo(() => stacks().map((stack) => stack.key));
	const inStack = (key: string) =>
		stacks().find((stack) => stack.key === key)?.notifications ?? [];

	return (
		<Show when={center().cover === 'locked' || center().cover === 'shade'}>
			<div class={['phone-lock', { shade: center().cover === 'shade' }]}>
				<div class='phone-lock-date'>{DATE.format(now())}</div>
				<div class='phone-lock-time'>{TIME.format(now())}</div>
				<div class='phone-lock-list'>
					<For each={keys()}>
						{(key) => (
							<NotificationStack
								notifications={inStack(key)}
								control={props.control}
							/>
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
