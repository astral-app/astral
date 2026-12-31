import { For, Show, createSignal } from 'solid-js';

import type { Session } from '~/studio/session';

import { phoneSnapshot } from '~/studio/sim/phone-canvas';

import {
	type CellRun,
	type NotebookCell,
	type NotebookTarget,
	type ValueShape,
	cellText,
	newCell,
	pluginSource,
	readAnswer,
	savedCells,
	savedText,
	tableColumns,
} from './notebook-cells';

const STORAGE_KEY = 'astral.studio.notebook';
const SNAPSHOT_WIDTH = 180;
const SETTLE_MS = 250;

function settle(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
}

function ShapeView(props: { shape: ValueShape }) {
	const columns = () => tableColumns(props.shape);

	return (
		<Show
			when={props.shape.entries}
			fallback={
				<code class={['notebook-value', `notebook-${props.shape.type}`]}>
					{props.shape.text}
				</code>
			}
		>
			{(entries) => (
				<Show
					when={columns()}
					fallback={
						<details class='notebook-table' open={entries().length <= 8}>
							<summary>
								{props.shape.text} · {entries().length + (props.shape.more ?? 0)}{' '}
								entries
							</summary>
							<For each={entries()}>
								{(entry) => (
									<div class='notebook-entry'>
										<code class='notebook-key'>{entry[0]}</code>
										<ShapeView shape={entry[1]} />
									</div>
								)}
							</For>
							<Show when={props.shape.more}>
								<div class='console-empty'>and {props.shape.more} more</div>
							</Show>
						</details>
					}
				>
					{(names) => (
						<table class='notebook-grid'>
							<thead>
								<tr>
									<th />
									<For each={names()}>{(name) => <th>{name}</th>}</For>
								</tr>
							</thead>
							<tbody>
								<For each={entries()}>
									{(entry) => (
										<tr>
											<th>{entry[0]}</th>
											<For each={names()}>
												{(name) => <td>{cellText(entry[1], name)}</td>}
											</For>
										</tr>
									)}
								</For>
							</tbody>
						</table>
					)}
				</Show>
			)}
		</Show>
	);
}

function RunView(props: { run: CellRun }) {
	return (
		<div class='notebook-run'>
			<div class='notebook-values'>
				<Show
					when={props.run.error}
					fallback={
						<For
							each={props.run.values}
							fallback={<span class='console-empty'>No value</span>}
						>
							{(shape) => <ShapeView shape={shape} />}
						</For>
					}
				>
					{(error) => <code class='notebook-error'>{error()}</code>}
				</Show>
				<span class='notebook-meta'>
					{props.run.target === 'sim' ? 'Sim' : 'Phone'} · {Math.round(props.run.ms)} ms
				</span>
			</div>
			<Show when={props.run.screen}>
				{(screen) => (
					<img
						class='notebook-screen'
						src={screen()}
						alt='The screen after the cell ran'
					/>
				)}
			</Show>
		</div>
	);
}

/**
 * A Lua notebook: cells run in the addon on the sim or the paired phone, showing their values and the screen after each.
 * @param props The session to run in and the plugin's name on the phone.
 * @returns The panel.
 */
export function NotebookPanel(props: { session: Session; name: string }) {
	const [cells, setCells] = createSignal<NotebookCell[]>(
		savedCells(localStorage.getItem(STORAGE_KEY)),
	);
	const [target, setTarget] = createSignal<NotebookTarget>('sim');
	const [running, setRunning] = createSignal<string | null>(null);

	function save(next: NotebookCell[]) {
		setCells(next);
		localStorage.setItem(STORAGE_KEY, savedText(next));
	}

	function change(id: string, patch: Partial<NotebookCell>) {
		save(cells().map((cell) => (cell.id === id ? { ...cell, ...patch } : cell)));
	}

	function insertAfter(id: string | null) {
		const next = [...cells()];
		const at = id === null ? next.length : next.findIndex((cell) => cell.id === id) + 1;
		const added = newCell();
		next.splice(at, 0, added);
		save(next);
		requestAnimationFrame(() =>
			document.querySelector<HTMLTextAreaElement>(`[data-cell='${added.id}']`)?.focus(),
		);
	}

	function remove(id: string) {
		const next = cells().filter((cell) => cell.id !== id);
		save(next.length > 0 ? next : [newCell()]);
	}

	async function evaluate(code: string, on: NotebookTarget): Promise<string> {
		try {
			return on === 'sim'
				? await props.session.control.evalShapes(code)
				: await props.session.evalOnDevice(props.name, code);
		} catch (error) {
			return on === 'sim'
				? `error: ${(error as Error).message}`
				: 'error: No device bridge answered. Start one with whizzler astral dev bridge and push the plugin first.';
		}
	}

	async function run(cell: NotebookCell) {
		const on = target();
		setRunning(cell.id);
		const started = performance.now();
		const answer = readAnswer(await evaluate(cell.code, on));
		const ms = performance.now() - started;
		await settle();
		const screen =
			on === 'sim' ? phoneSnapshot(SNAPSHOT_WIDTH) : await props.session.deviceScreen();
		change(cell.id, { run: { target: on, ...answer, ms, screen } });
		setRunning(null);
	}

	async function runAll() {
		for (const cell of cells()) {
			if (cell.code.trim()) {
				await run(cell);
			}
		}
	}

	function keydown(event: KeyboardEvent, cell: NotebookCell) {
		if (event.key === 'Enter' && (event.shiftKey || event.metaKey || event.ctrlKey)) {
			event.preventDefault();
			void run(cell).then(() => event.shiftKey && insertAfter(cell.id));
		}
	}

	return (
		<div class='history-panel notebook'>
			<div class='console-row'>
				<For each={['sim', 'phone'] as const}>
					{(on) => (
						<button
							class='console-fire'
							type='button'
							data-variant={target() === on ? 'primary' : 'secondary'}
							data-size='sm'
							aria-pressed={target() === on ? 'true' : 'false'}
							title={
								on === 'sim'
									? 'Run cells in the simulated phone'
									: 'Run cells in the plugin pushed to the paired phone'
							}
							onClick={() => setTarget(on)}
						>
							{on === 'sim' ? 'Sim' : 'Phone'}
						</button>
					)}
				</For>
				<button
					class='console-fire'
					type='button'
					data-size='sm'
					onClick={() => void runAll()}
				>
					Run all
				</button>
				<button
					class='console-fire'
					type='button'
					data-size='sm'
					onClick={() => insertAfter(null)}
				>
					Add cell
				</button>
				<button
					class='console-fire'
					type='button'
					data-size='sm'
					disabled={!pluginSource(cells())}
					title='Save the kept cells as a plugin folder'
					onClick={() =>
						props.session.exportNotebook(
							props.name || 'Notebook',
							pluginSource(cells()),
						)
					}
				>
					Export as plugin
				</button>
			</div>
			<For each={cells()} keyed={(cell) => cell.id}>
				{(cell, index) => (
					<div
						class='notebook-cell'
						data-running={running() === cell().id ? 'true' : undefined}
					>
						<div class='notebook-gutter'>
							<span class='notebook-index'>[{index() + 1}]</span>
							<button
								class='console-fire'
								type='button'
								data-size='sm'
								disabled={running() !== null}
								title='Run (Shift+Enter runs and adds a cell)'
								onClick={() => void run(cell())}
							>
								Run
							</button>
							<label
								class='notebook-keep'
								title='Include this cell when exporting the plugin'
							>
								<input
									type='checkbox'
									checked={cell().kept}
									onChange={(event) =>
										change(cell().id, { kept: event.currentTarget.checked })
									}
								/>
								Keep
							</label>
							<button
								class='console-fire'
								type='button'
								data-size='sm'
								aria-label={`Delete cell ${index() + 1}`}
								onClick={() => remove(cell().id)}
							>
								Delete
							</button>
						</div>
						<div class='notebook-body'>
							<textarea
								class='notebook-code'
								data-cell={cell().id}
								spellcheck={false}
								aria-label={`Cell ${index() + 1}`}
								placeholder='astral.discord.me().username'
								rows={Math.max(2, cell().code.split('\n').length)}
								value={cell().code}
								onInput={(event) =>
									change(cell().id, { code: event.currentTarget.value })
								}
								onKeyDown={(event) => keydown(event, cell())}
							/>
							<Show when={cell().run}>{(result) => <RunView run={result()} />}</Show>
						</div>
					</div>
				)}
			</For>
		</div>
	);
}
