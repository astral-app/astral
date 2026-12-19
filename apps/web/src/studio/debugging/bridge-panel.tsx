import { For, createMemo, createSignal, onSettled } from 'solid-js';

import type { Session } from '~/studio/session';

import {
	type BridgeChannel,
	type BridgeEntry,
	inputEntry,
	keepEntries,
	matchingEntries,
	newerCalls,
	opsEntry,
	platformEntry,
} from './bridge-calls';
import { type DrawnNode, drawnNodes, renderOps } from './render-ops';

const REFRESH_MS = 500;
const CHANNELS: { channel: BridgeChannel; label: string; hint: string }[] = [
	{ channel: 'invoke', label: 'invoke', hint: 'What the renderer told the phone' },
	{
		channel: 'applyOps',
		label: 'applyOps',
		hint: 'The nodes each frame created, changed or removed',
	},
	{ channel: 'platform', label: 'platform', hint: 'What core asked of the platform side' },
];

/**
 * The sim's bridge: inputs from the renderer, each frame's node operations, and core's platform requests.
 * @param props The session whose phone to watch.
 * @returns The panel.
 */
export function BridgePanel(props: { session: Session }) {
	const [entries, setEntries] = createSignal<BridgeEntry[]>([]);
	const [filter, setFilter] = createSignal('');
	const [channels, setChannels] = createSignal<ReadonlySet<BridgeChannel>>(
		new Set(CHANNELS.map(({ channel }) => channel)),
	);
	const shown = createMemo(() => matchingEntries(entries(), filter(), channels()).toReversed());
	const phone = props.session.control.phone;
	let sequence = 0;
	let lastCall = 0;
	let drawn: Map<number, DrawnNode> | undefined;

	function add(entry: BridgeEntry) {
		setEntries((kept) => keepEntries(kept, [entry]));
	}

	function toggle(channel: BridgeChannel) {
		const next = new Set(channels());

		if (!next.delete(channel)) {
			next.add(channel);
		}

		setChannels(next);
	}

	async function refresh() {
		if (!phone.on || document.hidden) {
			return;
		}

		const fetched = await props.session.control.bridgeCalls(lastCall).catch(() => null);
		const fresh = newerCalls(lastCall, fetched ?? []);

		if (fresh.length > 0) {
			lastCall = fresh.at(-1)?.id ?? lastCall;
			setEntries((kept) =>
				keepEntries(
					kept,
					fresh.map((call) => platformEntry(call, Date.now())),
				),
			);
		}
	}

	onSettled(() => {
		void refresh();
		const timer = setInterval(() => void refresh(), REFRESH_MS);
		const stopInputs = phone.onInput((happened) => {
			sequence += 1;
			add(inputEntry(happened, sequence, Date.now()));
		});
		const stopFrames = phone.onFrame((frame) => {
			const now = drawnNodes(frame.tree);
			const ops = drawn ? renderOps(drawn, now) : [];
			drawn = now;

			if (ops.length > 0) {
				sequence += 1;
				add(opsEntry(ops, sequence, Date.now()));
			}
		});

		return () => {
			clearInterval(timer);
			stopInputs();
			stopFrames();
		};
	});

	return (
		<div class='history-panel'>
			<div class='console-row'>
				<input
					class='pg-input'
					type='search'
					placeholder='Filter, or #id for one node'
					aria-label='Filter bridge messages'
					value={filter()}
					onInput={(event) => setFilter(event.currentTarget.value)}
				/>
				<For each={CHANNELS}>
					{({ channel, label, hint }) => (
						<button
							class='console-fire'
							type='button'
							data-variant={channels().has(channel) ? 'primary' : 'secondary'}
							data-size='sm'
							title={hint}
							aria-pressed={channels().has(channel) ? 'true' : 'false'}
							onClick={() => toggle(channel)}
						>
							{label}
						</button>
					)}
				</For>
			</div>
			<For
				each={shown()}
				keyed={(entry) => entry.key}
				fallback={<div class='console-empty'>Nothing crossed the bridge yet.</div>}
			>
				{(entry) => (
					<div class='timeline-entry'>
						<span class={['timeline-kind', `bridge-${entry().channel}`]}>
							{entry().channel}
						</span>
						<code class='bridge-detail'>
							{entry().title}
							{entry().detail ? `\n${entry().detail}` : ''}
						</code>
						<span class='console-muted'>{entry().reply}</span>
					</div>
				)}
			</For>
		</div>
	);
}
