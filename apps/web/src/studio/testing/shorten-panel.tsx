import { Show, createSignal, onCleanup } from 'solid-js';

import type { Session } from '~/studio/session';
import { Button } from '~/ui';

import type { Crash } from './hunt';
import { type Shortened, shortenAddon } from './shorten';

function codeOf({ files }: Shortened): string {
	const parts = Object.entries(files).filter(([, text]) => text.trim() !== '');

	return parts.length === 1
		? (parts[0]?.[1] ?? '')
		: parts.map(([path, text]) => `-- ${path}\n${text}`).join('\n');
}

/**
 * Cuts the addon down to the lines that still make it fail the same way.
 * @param props The session and how its addon fails.
 * @returns A button, then the lines that are left.
 */
export function ShortenedAddon(props: { session: Session; crash: Crash }) {
	const [left, setLeft] = createSignal<Shortened>();
	const [working, setWorking] = createSignal(false);
	const [problem, setProblem] = createSignal<string>();
	let turn = 0;

	function stop() {
		turn += 1;
		setWorking(false);
	}

	onCleanup(() => {
		turn += 1;
	});

	async function start() {
		const mine = (turn += 1);

		setWorking(true);
		setProblem(undefined);
		setLeft(undefined);

		try {
			await shortenAddon(props.session.control, props.crash, (now) => {
				if (mine === turn) {
					setLeft(now);
				}

				return mine === turn;
			});
		} catch (failure) {
			if (mine === turn) {
				setProblem((failure as Error).message);
			}
		}

		if (mine === turn) {
			setWorking(false);
		}
	}

	return (
		<div class='find-edit'>
			<Button
				variant='secondary'
				size='sm'
				onClick={() => (working() ? stop() : void start())}
			>
				{working() ? 'Stop' : 'Show only the lines that matter'}
			</Button>
			<Show when={problem()}>
				{(text) => <pre class='console-pre tests-error'>{text()}</pre>}
			</Show>
			<Show when={left()}>
				{(now) => (
					<>
						<p class='console-muted'>
							{now().lines} of {now().lines_before} lines still make it fail
							{now().done ? '.' : ', looking for more to leave out…'}
						</p>
						<pre class='console-pre'>{codeOf(now())}</pre>
						<Show when={now().done}>
							<Button
								variant='secondary'
								size='sm'
								onClick={() => void navigator.clipboard.writeText(codeOf(now()))}
							>
								Copy these lines
							</Button>
						</Show>
					</>
				)}
			</Show>
		</div>
	);
}
