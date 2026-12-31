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
import { Together, type TogetherNews, describeParting } from './together';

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
const NO_NEWS: TogetherNews = { partings: {}, missed: {} };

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
						main.details,
						main.media,
					),
				);

			return { platform, locale: entry.locale, label: `${label} · ${entry.label}`, session };
		}),
	);
}

function MatrixPhone(props: { cell: MatrixCell; studio: Studio; notes: string[] }) {
	const scale = () => CELL_HEIGHT / frameSize(props.cell.platform).height;

	return (
		<figure class={['matrix-cell', { parted: props.notes.length > 0 }]}>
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
			<For each={props.notes}>{(note) => <p class='matrix-note'>{note}</p>}</For>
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
	const [isTogether, setTogether] = createSignal(false);
	const [news, setNews] = createSignal<TogetherNews>(NO_NEWS);
	let together: Together | undefined;

	function part() {
		together?.stop();
		together = undefined;
		setNews(NO_NEWS);
	}

	function moveTogether(on: boolean, members: MatrixCell[]) {
		part();

		if (on && members.length > 1) {
			together = new Together(
				members.map(({ platform, locale, session }) => ({
					platform,
					locale,
					phone: session.control.phone,
					plugin: () => session.control.addonId,
				})),
				setNews,
			);
			void together.lead();
		}
	}

	function notesFor(cell: MatrixCell, index: number): string[] {
		const parting = news().partings[cell.locale];
		const missed = news().missed[index];

		return [...(missed ? [missed] : []), ...(parting ? describeParting(parting) : [])];
	}

	function stop() {
		part();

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
	createEffect(
		() => ({
			on: isTogether(),
			members: cells(),
			running: cells().filter(({ session }) => session.control.phone.on).length,
		}),
		({ on, members }) => moveTogether(on, members),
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
					<label title='What you do on one phone happens on all of them'>
						<input
							type='checkbox'
							checked={isTogether()}
							onChange={(event) => setTogether(event.currentTarget.checked)}
						/>
						Together
					</label>
				</div>
				<Show when={cells().length > 0}>
					<div class='matrix-grid'>
						<For each={cells()}>
							{(cell, index) => (
								<MatrixPhone
									cell={cell}
									studio={props.studio}
									notes={notesFor(cell, index())}
								/>
							)}
						</For>
					</div>
				</Show>
			</DialogContent>
		</Dialog>
	);
}
