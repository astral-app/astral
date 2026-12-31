import {
	Dialog,
	DialogBackdrop,
	DialogClose,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Match, Switch, createSignal } from 'solid-js';

import { functionsFor } from '../engine/checker';
import type { Found } from '../engine/rust/function-finder-search.gen';

export type FunctionFinderProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	insert: (call: string) => void;
};

type Answer =
	| { state: 'idle' }
	| { state: 'found'; functions: Found[] }
	| { state: 'unreadable'; reason: string };

const SEARCH_DELAY_MS = 250;
const EXAMPLE = '"175928847299117063" -> 1462015105796';

function FoundRow(props: { found: Found; pick: () => void }) {
	return (
		<li>
			<button
				type='button'
				class='pg-found'
				title={`Insert ${props.found.path}`}
				onClick={() => props.pick()}
			>
				<code class='pg-found-call'>{props.found.call}</code>
				<span class='pg-found-doc'>
					{props.found.fit === 'partial' ? 'Part of its answer fits. ' : ''}
					{props.found.doc || props.found.detail}
				</span>
			</button>
		</li>
	);
}

/**
 * Finds the built-in function that gives the answers somebody wants; picking one inserts the call.
 * @param props Whether it's open and where the call goes.
 * @returns The dialog.
 */
export function FunctionFinder(props: FunctionFinderProps) {
	const [question, setQuestion] = createSignal('');
	const [answer, setAnswer] = createSignal<Answer>({ state: 'idle' });
	let waiting: ReturnType<typeof setTimeout> | undefined;
	let latest = 0;

	async function search(text: string, turn: number) {
		const next = await functionsFor(text).then(
			(functions): Answer => ({ state: 'found', functions }),
			(error: Error): Answer => ({ state: 'unreadable', reason: error.message }),
		);

		if (turn === latest) {
			setAnswer(next);
		}
	}

	function ask(text: string) {
		setQuestion(text);
		clearTimeout(waiting);
		latest += 1;

		if (text.includes('->')) {
			const turn = latest;

			waiting = setTimeout(() => void search(text, turn), SEARCH_DELAY_MS);
		} else {
			setAnswer({ state: 'idle' });
		}
	}

	function pick(found: Found) {
		props.insert(found.call);
		props.onOpenChange(false);
	}

	const functions = () => {
		const current = answer();

		return current.state === 'found' ? current.functions : [];
	};

	const reason = () => {
		const current = answer();

		return current.state === 'unreadable' ? current.reason : '';
	};

	return (
		<Dialog open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<DialogBackdrop />
			<DialogContent class='pg-project pg-finder'>
				<header class='pg-project-head'>
					<DialogTitle class='pg-project-title'>Find a function by example</DialogTitle>
				</header>
				<DialogDescription class='pg-found-doc'>
					Write what goes in, an arrow and the answer you want. A second line with another
					example narrows the list.
				</DialogDescription>
				<textarea
					class='pg-input pg-finder-question'
					aria-label='Examples'
					rows={3}
					spellcheck={false}
					placeholder={EXAMPLE}
					value={question()}
					onInput={(event) => ask(event.currentTarget.value)}
				/>
				<div aria-live='polite'>
					<Switch>
						<Match when={reason()}>
							<p class='pg-found-doc'>{reason()}</p>
						</Match>
						<Match when={answer().state === 'found' && functions().length === 0}>
							<p class='pg-found-doc'>No built-in function gives that answer.</p>
						</Match>
						<Match when={functions().length > 0}>
							<ul class='pg-found-list'>
								<For each={functions()}>
									{(found) => (
										<FoundRow found={found} pick={() => pick(found)} />
									)}
								</For>
							</ul>
						</Match>
					</Switch>
				</div>
				<footer class='pg-project-foot'>
					<DialogClose data-variant='secondary' data-size='sm' class='pg-btn'>
						Close
					</DialogClose>
				</footer>
			</DialogContent>
		</Dialog>
	);
}
