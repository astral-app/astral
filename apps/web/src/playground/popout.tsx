import './popout.css';

import { For, createSignal, onSettled } from 'solid-js';
import { render } from '@solidjs/web';

import type { Session } from './session';
import type { Studio } from './studio';

import { ICON_SCREENS, PHONE_HEIGHT, PHONE_WIDTH, SCREENS } from './device';
import { Phone } from './phone';

type PopoutProps = { window: Window; session: Session; studio: Studio; popIn: () => void };
type StageProps = PopoutProps;
type WindowSize = { width: number; height: number };
type PictureInPicture = { requestWindow: (options: WindowSize) => Promise<Window> };
type PipGlobal = { documentPictureInPicture?: PictureInPicture };

// Room around the phone in the popped-out window, and the screen tabs above it.
const PAD = 16;
const BAR = 40;

/** The phone's own window, sized to its aspect ratio at a height that fits the screen. */
function windowSize(): WindowSize {
	const height = Math.min(Math.round(screen.availHeight * 0.85), PHONE_HEIGHT + BAR + PAD * 2);
	const scale = (height - BAR - PAD * 2) / PHONE_HEIGHT;

	return { width: Math.round(PHONE_WIDTH * scale + PAD * 2), height };
}

/** Copies the page's stylesheets into another window, so the phone looks the same there. */
function copyStyles(target: Document) {
	for (const node of document.querySelectorAll('link[rel="stylesheet"], style')) {
		target.head.append(node.cloneNode(true));
	}
}

/**
 * Opens a window for the phone: Document Picture-in-Picture where the browser has it, so it stays on top, else a popup.
 * @returns The window, or null when the browser blocked it.
 */
async function openWindow(): Promise<Window | null> {
	const size = windowSize();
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
 * @returns The window getter, and functions to pop the phone out and back in.
 */
export function createPopout() {
	const [current, setCurrent] = createSignal<Window | null>(null);

	async function popOut() {
		if (current()) {
			current()?.focus();

			return;
		}

		const opened = await openWindow();

		if (!opened) {
			return;
		}

		opened.addEventListener('pagehide', () => setCurrent(null));
		addEventListener('pagehide', () => opened.close());
		setCurrent(opened);
	}

	function popIn() {
		current()?.close();
		setCurrent(null);
	}

	return { window: current, popOut, popIn };
}

/**
 * The popped-out window's page: screen tabs, a way back, and the phone scaled to fit.
 * @param props The window, the session and studio, and how to pop back in.
 * @returns The stage.
 */
function Stage(props: StageProps) {
	const [scale, setScale] = createSignal(1);

	function fit() {
		const width = props.window.innerWidth - PAD * 2;
		const height = props.window.innerHeight - BAR - PAD * 2;

		setScale(Math.max(0.3, Math.min(width / PHONE_WIDTH, height / PHONE_HEIGHT)));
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
				<button type='button' class='pp-tab pp-back' onClick={() => props.popIn()}>
					Pop back in
				</button>
			</nav>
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

		return render(
			() => <Stage window={opened} session={session} studio={studio} popIn={popIn} />,
			body,
		);
	});

	return null;
}
