import './popout.css';

import { For, Show, createSignal, onSettled } from 'solid-js';
import { render } from '@solidjs/web';

import type { PhonePlatform, Session } from './session';
import type { Studio } from './studio';

import { movePhoneTo } from './sim/phone-window';
import { frameSize, type PhoneSize } from './phone-size';
import { ICON_SCREENS, SCREENS } from './device';
import { Phone } from './phone';
import { HeldOffline } from './unsupported';

type PopoutProps = { window: Window; session: Session; studio: Studio; popIn: () => void };
type StageProps = Omit<PopoutProps, 'popIn'> & { popIn?: () => void };
type PictureInPicture = { requestWindow: (options: PhoneSize) => Promise<Window> };
type PipGlobal = { documentPictureInPicture?: PictureInPicture };

// Room around the phone in the popped-out window, and the screen tabs above it.
const PAD = 16;
const BAR = 40;

/** The phone's own window, sized to its aspect ratio at a height that fits the screen. */
function windowSize(phone: PhoneSize): PhoneSize {
	const height = Math.min(Math.round(screen.availHeight * 0.85), phone.height + BAR + PAD * 2);
	const scale = (height - BAR - PAD * 2) / phone.height;

	return { width: Math.round(phone.width * scale + PAD * 2), height };
}

/** Copies the page's stylesheets into another window, so the phone looks the same there. */
function copyStyles(target: Document) {
	for (const node of document.querySelectorAll('link[rel="stylesheet"], style')) {
		target.head.append(node.cloneNode(true));
	}
}

/**
 * Opens a window for the phone: Document Picture-in-Picture where the browser has it, so it stays on top, else a popup.
 * @param platform The simulated phone, whose size the window takes.
 * @returns The window, or null when the browser blocked it.
 */
async function openWindow(platform: PhonePlatform): Promise<Window | null> {
	const size = windowSize(frameSize(platform));
	const pip = (globalThis as PipGlobal).documentPictureInPicture;
	const opened = pip
		? await pip.requestWindow(size).catch(() => null)
		: open('', 'astral-phone', `popup,width=${size.width},height=${size.height}`);

	if (!opened) {
		return null;
	}

	opened.document.title = 'astral phone';
	copyStyles(opened.document);

	return opened;
}

/**
 * Whether the phone is in its own window, for this visit only.
 * @param platform The simulated phone, whose size the window takes.
 * @returns The window getter, and functions to pop the phone out and back in.
 */
export function createPopout(platform: () => PhonePlatform) {
	const [current, setCurrent] = createSignal<Window | null>(null);

	function show(next: Window | null) {
		movePhoneTo(next ?? undefined);
		setCurrent(next);
	}

	async function popOut() {
		if (current()) {
			current()?.focus();

			return;
		}

		const opened = await openWindow(platform());

		if (!opened) {
			return;
		}

		opened.addEventListener('pagehide', () => show(null));
		addEventListener('pagehide', () => opened.close());
		show(opened);
	}

	function popIn() {
		current()?.close();
		show(null);
	}

	return { window: current, popOut, popIn };
}

/**
 * The popped-out window's page: screen tabs, a way back, and the phone scaled to fit.
 * @param props The window, the session and studio, and how to pop back in when the phone has a studio to go back to.
 * @returns The stage.
 */
export function PhoneStage(props: StageProps) {
	const [scale, setScale] = createSignal(1);

	function fit() {
		const width = props.window.innerWidth - PAD * 2;
		const height = props.window.innerHeight - BAR - PAD * 2;

		const phone = frameSize(props.session.platform, props.session.shape);

		setScale(Math.max(0.3, Math.min(width / phone.width, height / phone.height)));
	}

	onSettled(() => {
		fit();
		props.window.addEventListener('resize', fit);

		return () => props.window.removeEventListener('resize', fit);
	});

	return (
		<div class='pp'>
			<nav class='pp-bar' aria-label='Screen'>
				<For each={props.studio.mode === 'icon-pack' ? ICON_SCREENS : SCREENS}>
					{(entry) => (
						<button
							type='button'
							class='pp-tab'
							aria-pressed={
								props.session.route.split('/')[0] === entry.value ? 'true' : 'false'
							}
							onClick={() => props.session.navigate(entry.value)}
						>
							{entry.label}
						</button>
					)}
				</For>
				<Show when={props.popIn}>
					{(popIn) => (
						<button type='button' class='pp-tab pp-back' onClick={() => popIn()()}>
							Pop back in
						</button>
					)}
				</Show>
			</nav>
			<HeldOffline session={props.session} />
			<div class='pp-stage'>
				<div style={{ zoom: String(scale()) }}>
					<Phone session={props.session} studio={props.studio} />
				</div>
			</div>
		</div>
	);
}

/**
 * Draws the phone into its own window. It shares this page's signals, so it updates live.
 * @param props The window, the session and studio, and how to pop back in.
 * @returns Nothing in this page.
 */
export function PhonePopout(props: PopoutProps) {
	// The window is read once: after it closes, the `<Show>` around this has no window left to read.
	const opened = props.window;
	const { session, studio, popIn } = props;

	onSettled(() => {
		const body = opened.document.body;

		body.classList.add('pp-body');

		let close: (() => void) | undefined;
		let isGone = false;

		queueMicrotask(() => {
			if (!isGone) {
				close = render(
					() => (
						<PhoneStage
							window={opened}
							session={session}
							studio={studio}
							popIn={popIn}
						/>
					),
					body,
				);
			}
		});

		return () => {
			isGone = true;
			close?.();
		};
	});

	return null;
}
