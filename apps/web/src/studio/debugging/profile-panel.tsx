import { For, Show, createMemo } from 'solid-js';

import type { Session } from '~/studio/session';
import { Button } from '~/ui';

import type { HeapSnapshot, Instruments, MemorySample } from './instruments';

type ProfilePanelProps = {
	session: Session;
	instruments: Instruments;
	plugin: string;
	reveal: (line: number) => void;
};

const SHOWN_ROWS = 12;
const BYTES_PER_KIB = 1024;
const SPARK_WIDTH = 160;
const SPARK_HEIGHT = 28;
const PERCENT = 100;

function share(count: number, total: number): string {
	return total > 0 ? `${((count / total) * PERCENT).toFixed(1)}%` : '0%';
}

function kibibytes(bytes: number): string {
	return `${(bytes / BYTES_PER_KIB).toFixed(0)} KiB`;
}

function sparkline(samples: MemorySample[]): string {
	const first = samples[0]?.at ?? 0;
	const span = Math.max(1, (samples.at(-1)?.at ?? first) - first);
	const peak = Math.max(1, ...samples.map((sample) => sample.bytes));

	return samples
		.map((sample) => {
			const across = ((sample.at - first) / span) * SPARK_WIDTH;
			const up = SPARK_HEIGHT - (sample.bytes / peak) * SPARK_HEIGHT;

			return `${across.toFixed(1)},${up.toFixed(1)}`;
		})
		.join(' ');
}

function tableLabel(table: HeapSnapshot['tables'][number]): string {
	return table.count > 1
		? `${table.count} tables, ${table.entries} entries`
		: `${table.entries} entries`;
}

function byPlugin(samples: MemorySample[]): [string, MemorySample[]][] {
	const groups = new Map<string, MemorySample[]>();

	for (const sample of samples) {
		groups.set(sample.plugin, [...(groups.get(sample.plugin) ?? []), sample]);
	}

	return [...groups.entries()];
}

/**
 * Measures the addon on the phone: where its instructions go, which lines ran, and how its Lua heap grew.
 * @param props The session to measure, the instruments holding the result, the addon's id and how to jump to a line.
 * @returns The panel.
 */
export function ProfilePanel(props: ProfilePanelProps) {
	const report = () => props.instruments.report;
	const covered = createMemo(() => props.instruments.coverageOf(props.plugin).size);
	const isOwn = (entry: { chunk: string }) => entry.chunk === props.plugin;

	const fileOf = (chunk: string) => (chunk === props.plugin ? 'main.lua' : chunk);

	function where(entry: { chunk: string; line: number }) {
		return entry.line > 0 ? `${fileOf(entry.chunk)}:${entry.line}` : fileOf(entry.chunk);
	}

	return (
		<div class='debugger-panel'>
			<div class='debugger-controls'>
				<Show
					when={props.instruments.running}
					fallback={
						<>
							<Button
								variant='primary'
								size='sm'
								onClick={() => void props.instruments.start(props.session, true)}
							>
								Profile from launch
							</Button>
							<Button
								variant='secondary'
								size='sm'
								onClick={() => void props.instruments.start(props.session, false)}
							>
								Profile from now
							</Button>
						</>
					}
				>
					<Button
						variant='primary'
						size='sm'
						onClick={() => void props.instruments.stop(props.session)}
					>
						Stop
					</Button>
				</Show>
				<Button
					variant='secondary'
					size='sm'
					onClick={() => void props.instruments.snapshotHeap(props.session, props.plugin)}
				>
					Snapshot heap
				</Button>
				<Show when={(report() || props.instruments.heap) && !props.instruments.running}>
					<Button variant='secondary' size='sm' onClick={() => props.instruments.clear()}>
						Clear
					</Button>
					<Show when={report()}>
						{(found) => (
							<span class='console-muted'>
								{found().samples} samples, {covered()} lines of main.lua ran
							</span>
						)}
					</Show>
				</Show>
			</div>
			<Show when={props.instruments.running}>
				<p class='console-muted'>
					Sampling the Lua stack every 5,000 instructions and counting each line that
					runs. Use the phone, then stop.
				</p>
			</Show>
			<Show when={props.instruments.error}>
				{(error) => <pre class='console-pre tests-error'>{error()}</pre>}
			</Show>
			<Show when={props.instruments.heap}>
				{(heap) => (
					<div class='debugger-state'>
						<section>
							<h4>Heap {kibibytes(heap().heap_bytes)}</h4>
							<For each={heap().kinds}>
								{(kind) => (
									<div class='console-row'>
										<code>{kind.kind}</code>
										<span>{kind.count}</span>
										<span class='console-muted'>{kibibytes(kind.bytes)}</span>
									</div>
								)}
							</For>
							<Show when={heap().truncated}>
								<p class='console-muted'>stopped after 200,000 objects</p>
							</Show>
						</section>
						<section>
							<h4>Largest tables</h4>
							<For each={heap().tables.slice(0, SHOWN_ROWS)}>
								{(table) => (
									<div class='console-row'>
										<code>{table.path}</code>
										<span class='console-muted'>{tableLabel(table)}</span>
										<span>{kibibytes(table.bytes)}</span>
									</div>
								)}
							</For>
						</section>
					</div>
				)}
			</Show>
			<Show
				when={!props.instruments.running && report()}
				fallback={
					<Show when={!props.instruments.running}>
						<p class='console-muted'>
							Profile to see which functions and lines the addon spends its
							instructions in, how its Lua heap grows, and which lines of main.lua
							ran, marked in the editor's margin.
						</p>
					</Show>
				}
			>
				{(found) => (
					<div class='debugger-state'>
						<section>
							<h4>Functions</h4>
							<For
								each={found().functions.slice(0, SHOWN_ROWS)}
								fallback={
									<p class='console-muted'>no samples; it ran too little</p>
								}
							>
								{(entry) => (
									<button
										type='button'
										class='console-row profile-row'
										disabled={!isOwn(entry)}
										onClick={() => props.reveal(entry.line)}
									>
										<code>{entry.name}</code>
										<span class='console-muted'>{where(entry)}</span>
										<span>{share(entry.self, found().samples)} self</span>
										<span class='console-muted'>
											{share(entry.total, found().samples)} total
										</span>
									</button>
								)}
							</For>
						</section>
						<section>
							<h4>Lines</h4>
							<For each={found().lines.slice(0, SHOWN_ROWS)}>
								{(entry) => (
									<button
										type='button'
										class='console-row profile-row'
										disabled={!isOwn(entry)}
										onClick={() => props.reveal(entry.line)}
									>
										<code>{where(entry)}</code>
										<span>{share(entry.samples, found().samples)}</span>
									</button>
								)}
							</For>
						</section>
						<section>
							<h4>Lua heap</h4>
							<For
								each={byPlugin(found().memory)}
								fallback={<p class='console-muted'>no heap samples</p>}
							>
								{([plugin, samples]) => (
									<div class='console-row'>
										<code>{plugin}</code>
										<svg
											class='profile-spark'
											width={SPARK_WIDTH}
											height={SPARK_HEIGHT}
											viewBox={`0 0 ${SPARK_WIDTH} ${SPARK_HEIGHT}`}
											aria-hidden='true'
										>
											<polyline points={sparkline(samples)} />
										</svg>
										<span class='console-muted'>
											peak{' '}
											{kibibytes(
												Math.max(...samples.map((sample) => sample.bytes)),
											)}
										</span>
									</div>
								)}
							</For>
						</section>
					</div>
				)}
			</Show>
		</div>
	);
}
