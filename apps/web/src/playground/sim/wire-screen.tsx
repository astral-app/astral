import { For, Match, Show, Switch, createEffect, createSignal } from 'solid-js';

import {
	wireDiff,
	wireReplay,
	type WireDiff,
	type WireDifference,
	type WireReplay,
} from '~/playground/engine/preview';
import type { JsonValue } from '~/server/sync';

import { PhoenixScreen } from './phoenix-view';

type Compare = 'none' | 'previous' | 'file';

type Dump = { name: string; text: string };

type DiffLineProps = { difference: WireDifference };

function shown(value: JsonValue | undefined): string {
	return value === undefined || value === null ? 'unset' : JSON.stringify(value);
}

async function pickedDump(
	event: Event & { currentTarget: HTMLInputElement },
): Promise<Dump | undefined> {
	const file = event.currentTarget.files?.[0];

	return file ? { name: file.name, text: await file.text() } : undefined;
}

function isCompare(value: string): value is Compare {
	return value === 'none' || value === 'previous' || value === 'file';
}

function DiffLine(props: DiffLineProps) {
	return (
		<li class={`wire-diff-${props.difference.change}`}>
			<Show
				when={props.difference.change === 'prop'}
				fallback={`${props.difference.change === 'added' ? '+' : '−'} ${props.difference.path} (${props.difference.nodes} nodes)`}
			>
				~ {props.difference.path} <b>{props.difference.name}</b>{' '}
				{shown(props.difference.before)} → {shown(props.difference.after)}
			</Show>
		</li>
	);
}

/**
 * Replays a captured wire dump batch by batch, and diffs it against an earlier batch or another dump.
 * @returns The wire view.
 */
export function WireScreen() {
	const [dump, setDump] = createSignal<Dump | null>(null);
	const [other, setOther] = createSignal<Dump | null>(null);
	const [through, setThrough] = createSignal(1);
	const [replay, setReplay] = createSignal<WireReplay | null>(null);
	const [failure, setFailure] = createSignal<string | null>(null);
	const [compare, setCompare] = createSignal<Compare>('none');
	const [diff, setDiff] = createSignal<WireDiff | null>(null);

	async function open(event: Event & { currentTarget: HTMLInputElement }) {
		const picked = await pickedDump(event);

		if (!picked) {
			return;
		}

		setDump(picked);
		setThrough(1);
	}

	async function openOther(event: Event & { currentTarget: HTMLInputElement }) {
		const picked = await pickedDump(event);

		if (!picked) {
			return;
		}

		setOther(picked);
		setCompare('file');
	}

	createEffect(
		() => [dump(), through()] as const,
		([current, batch]) => {
			if (!current) {
				return;
			}

			setFailure(null);
			wireReplay(current.text, batch)
				.then((result) => {
					setReplay(result);

					if (batch === 1 && result.batches > 1) {
						setThrough(result.batches);
					}
				})
				.catch((error: Error) => setFailure(error.message));
		},
	);

	createEffect(
		() => [dump(), other(), compare(), through()] as const,
		([current, second, mode, batch]) => {
			setDiff(null);

			if (!current || mode === 'none') {
				return;
			}

			const request =
				mode === 'previous'
					? wireDiff(current.text, Math.max(1, batch - 1), current.text, batch)
					: second
						? wireDiff(current.text, batch, second.text, Number.MAX_SAFE_INTEGER)
						: undefined;

			request?.then(setDiff).catch((error: Error) => setFailure(error.message));
		},
	);

	return (
		<div class='wire-screen'>
			<p class='console-muted'>
				Open a <code>wire.jsonl</code> from <code>cargo astral vphone capture</code> or{' '}
				<code>cargo astral wire-dump</code> to see the screen Discord drew, batch by batch.
				Message text and image addresses arrive redacted, and views a UI-thread worklet
				animates draw without their background, since the wire never carries that state.
			</p>
			<div class='wire-controls'>
				<label class='wire-open'>
					Open dump
					<input type='file' accept='.jsonl,application/json' onChange={open} hidden />
				</label>
				<Show when={replay()}>
					{(current) => (
						<>
							<span class='console-muted'>{dump()?.name}</span>
							<input
								type='range'
								min='1'
								max={current().batches}
								value={through()}
								aria-label='Batch'
								onInput={(event) => setThrough(Number(event.currentTarget.value))}
							/>
							<span class='console-muted'>
								batch {through()} of {current().batches}
							</span>
							<select
								aria-label='Compare'
								value={compare()}
								onChange={(event) =>
									isCompare(event.currentTarget.value) &&
									setCompare(event.currentTarget.value)
								}
							>
								<option value='none'>No diff</option>
								<option value='previous'>Diff with the previous batch</option>
								<option value='file' disabled={!other()}>
									Diff with {other()?.name ?? 'another dump'}
								</option>
							</select>
							<label class='wire-open'>
								Open dump to compare
								<input
									type='file'
									accept='.jsonl,application/json'
									onChange={openOther}
									hidden
								/>
							</label>
						</>
					)}
				</Show>
			</div>
			<Show when={diff()}>
				{(current) => (
					<ul class='wire-diff'>
						<For
							each={current().differences}
							keyed={false}
							fallback={<li class='console-empty'>No differences.</li>}
						>
							{(difference) => <DiffLine difference={difference()} />}
						</For>
						<Show when={current().truncated}>
							<li class='console-muted'>Showing the first 500.</li>
						</Show>
					</ul>
				)}
			</Show>
			<Switch>
				<Match when={failure()}>
					{(message) => <div class='console-muted'>Could not replay it: {message()}</div>}
				</Match>
				<Match when={replay()?.tree}>
					{(tree) => (
						<div class='wire-phone'>
							<PhoenixScreen node={tree()} />
						</div>
					)}
				</Match>
				<Match when={replay()}>
					<div class='console-empty'>These batches never set a root view.</div>
				</Match>
			</Switch>
		</div>
	);
}
