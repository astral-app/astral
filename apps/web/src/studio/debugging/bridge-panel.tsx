import { For, createMemo, createSignal, onSettled } from 'solid-js';

import type { Session } from '~/studio/session';

import { type BridgeCall, joinCalls, matchingCalls } from './bridge-calls';

const REFRESH_MS = 500;

/**
 * Every request core made to the phone's platform side, with what the phone answered.
 * @param props The session whose phone to watch.
 * @returns The panel.
 */
export function BridgePanel(props: { session: Session }) {
	const [calls, setCalls] = createSignal<BridgeCall[]>([]);
	const [filter, setFilter] = createSignal('');
	const shown = createMemo(() => matchingCalls(calls(), filter()).toReversed());

	async function refresh() {
		if (!props.session.control.phone.on || document.hidden) {
			return;
		}

		const after = calls().at(-1)?.id ?? 0;
		const fetched = await props.session.control.bridgeCalls(after).catch(() => null);

		if (fetched) {
			setCalls((known) => (fetched.length > 0 && fetched[0].id < after ? fetched : joinCalls(known, fetched)));
		}
	}

	onSettled(() => {
		void refresh();
		const timer = setInterval(() => void refresh(), REFRESH_MS);

		return () => clearInterval(timer);
	});

	return (
		<div class='history-panel'>
			<input
				class='pg-input'
				type='search'
				placeholder='Filter by method or argument'
				aria-label='Filter bridge calls'
				value={filter()}
				onInput={(event) => setFilter(event.currentTarget.value)}
			/>
			<For
				each={shown()}
				keyed={(call) => call.id}
				fallback={<div class='console-empty'>Core has asked the platform nothing yet.</div>}
			>
				{(call) => (
					<div class='console-row'>
						<code>{call().detail}</code>
						<span class='console-muted'>{call().reply}</span>
					</div>
				)}
			</For>
		</div>
	);
}
