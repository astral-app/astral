import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Show, createEffect, createSignal, onCleanup, untrack } from 'solid-js';

import { Phone } from './phone';
import { frameSize } from './phone-size';
import { Session, type PhonePlatform } from './session';
import type { Studio } from './studio';

type MatrixDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	session: Session;
	studio: Studio;
};

type MatrixCell = { platform: PhonePlatform; locale: string; label: string; session: Session };

const PLATFORMS: { platform: PhonePlatform; label: string }[] = [
	{ platform: 'ios', label: 'iOS' },
	{ platform: 'android', label: 'Android' },
];
const LOCALES = [
	{ locale: 'en-US', label: 'English' },
	{ locale: 'de', label: 'German, long words' },
	{ locale: 'ar', label: 'Arabic, right to left' },
];
const CELL_HEIGHT = 520;

function cellsFor(main: Session, locales: string[]): MatrixCell[] {
	return PLATFORMS.flatMap(({ platform, label }) =>
		LOCALES.filter(({ locale }) => locales.includes(locale)).map((entry) => {
			const session = new Session();

			session.platform = platform;
			session.locale = entry.locale;
			session.denied = main.denied;
			session.fromLink = main.fromLink;
			void session
				.load()
				.then(() =>
					session.open(
						main.source,
						{},
						main.authors,
						'',
						main.files,
					),
				);

			return { platform, locale: entry.locale, label: `${label} · ${entry.label}`, session };
		}),
	);
}

function MatrixPhone(props: { cell: MatrixCell; studio: Studio }) {
	const scale = () => CELL_HEIGHT / frameSize(props.cell.platform).height;

	return (
		<figure class='matrix-cell'>
			<figcaption>{props.cell.label}</figcaption>
			<div
				class='matrix-stage'
				style={{
					width: `${frameSize(props.cell.platform).width * scale()}px`,
					height: `${CELL_HEIGHT}px`,
				}}
			>
				<div class='matrix-scaled' style={{ transform: `scale(${scale()})` }}>
					<Phone session={props.cell.session} studio={props.studio} />
				</div>
			</div>
		</figure>
	);
}

/**
 * Runs the addon on several phones at once, one per platform and language, to compare them side by side.
 * Each phone has its own storage, so nothing it does reaches the studio's main phone.
 * @param props Whether it's open, the session whose addon runs, and the studio it draws with.
 * @returns The dialog.
 */
export function MatrixDialog(props: MatrixDialogProps) {
	const [locales, setLocales] = createSignal(['en-US', 'ar']);
	const [cells, setCells] = createSignal<MatrixCell[]>([]);

	function stop() {
		for (const cell of untrack(cells)) {
			cell.session.control.phone.stop();
		}

		setCells([]);
	}

	function start(chosen = untrack(locales)) {
		stop();
		setCells(cellsFor(props.session, chosen));
	}

	createEffect(
		() => props.open,
		(open) => (open ? start() : stop()),
	);
	onCleanup(() => queueMicrotask(stop));

	function toggle(locale: string, on: boolean) {
		const chosen = on ? [...locales(), locale] : locales().filter((entry) => entry !== locale);

		setLocales(chosen);
		start(chosen);
	}

	return (
		<Dialog open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog matrix-dialog'>
				<DialogTitle class='ws-dialog-title'>Matrix</DialogTitle>
				<DialogDescription class='ws-dialog-message'>
					The addon on iOS and Android in each language, side by side. Each phone keeps
					its own storage.
				</DialogDescription>
				<div class='matrix-locales'>
					<For each={LOCALES}>
						{(entry) => (
							<label>
								<input
									type='checkbox'
									checked={locales().includes(entry.locale)}
									onChange={(event) =>
										toggle(entry.locale, event.currentTarget.checked)
									}
								/>
								{entry.label}
							</label>
						)}
					</For>
				</div>
				<Show when={cells().length > 0}>
					<div class='matrix-grid'>
						<For each={cells()}>
							{(cell) => <MatrixPhone cell={cell} studio={props.studio} />}
						</For>
					</div>
				</Show>
			</DialogContent>
		</Dialog>
	);
}
