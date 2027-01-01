import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';

import type { Session } from '~/studio/session';
import { download, slug } from '~/studio/export';
import { Button } from '~/ui';

import { type Block, Recording, TRACKS, draggedTo, stripSeconds } from './recording';

const SCALE = 80;

type Drag = { block: number; from: number; moved: number; stretch: boolean };

type RecordingPanelProps = { session: Session; title: string };

const RECORDINGS = new WeakMap<Session, Recording>();

function recordingOf(session: Session): Recording {
	const known = RECORDINGS.get(session) ?? new Recording(session.control);

	RECORDINGS.set(session, known);

	return known;
}

function seconds(at: number): string {
	return `${Number(at.toFixed(2))} s`;
}

/**
 * A recorded session on a strip with one track each for taps, people, network and time, edited by dragging.
 * @param props The session and the addon's name for saved files.
 * @returns The panel.
 */
export function RecordingPanel(props: RecordingPanelProps) {
	const recording = recordingOf(props.session);
	const [chosen, setChosen] = createSignal<number | null>(null);
	const [drag, setDrag] = createSignal<Drag | null>(null);
	const [later, setLater] = createSignal(false);
	const width = createMemo(() => stripSeconds(recording.blocks) * SCALE);
	const marks = createMemo(() =>
		Array.from({ length: stripSeconds(recording.blocks) }, (_, second) => second),
	);
	const picked = createMemo<Block | undefined>(() => recording.blocks[chosen() ?? -1]);
	const playing = () => recording.progress?.playing === true;
	const on = () => props.session.control.phone.on;

	onSettled(() => void recording.restore());

	async function take() {
		const { text } = await props.session.control.scenario(
			props.title,
			`studio.${slug(props.title)}`,
			0,
		);

		setChosen(null);
		await recording.open(text);
	}

	async function openFile(input: HTMLInputElement) {
		const file = input.files?.[0];

		input.value = '';

		if (file) {
			setChosen(null);
			await recording.open(await file.text());
		}
	}

	function save() {
		download(
			new Blob([recording.text], { type: 'application/toml' }),
			`${slug(recording.name, 'recording')}.toml`,
		);
	}

	function begin(event: PointerEvent, block: number, stretch: boolean) {
		event.stopPropagation();
		(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
		setChosen(block);
		setDrag({ block, from: event.clientX, moved: 0, stretch });
	}

	function drop() {
		const ended = drag();
		const block = ended ? recording.blocks[ended.block] : undefined;

		setDrag(null);

		if (!ended || !block || ended.moved === 0) {
			return;
		}

		if (ended.stretch) {
			const length = draggedTo(block.seconds, ended.moved, SCALE);

			void recording.edit({ kind: 'stretch', block: ended.block, seconds: length });
			return;
		}

		const at = draggedTo(block.at, ended.moved, SCALE);

		void recording.edit({ kind: 'move', block: ended.block, at, later: later() });
	}

	function nudge(event: KeyboardEvent, index: number) {
		const way = { ArrowLeft: -0.1, ArrowRight: 0.1 }[event.key];
		const block = recording.blocks[index];

		if (event.key === 'Delete' || event.key === 'Backspace') {
			event.preventDefault();
			remove();
		} else if (way && block) {
			event.preventDefault();
			void recording.edit({
				kind: 'move',
				block: index,
				at: Math.max(0, block.at + way),
				later: later(),
			});
		}
	}

	function remove() {
		const block = chosen();

		if (block !== null) {
			setChosen(null);
			void recording.edit({ kind: 'remove', block });
		}
	}

	function copy() {
		const block = chosen();
		const source = picked();

		if (block !== null && source) {
			void recording.edit({ kind: 'copy', block, at: source.at + 1 });
		}
	}

	function outcome(index: number) {
		return recording.progress?.done.find((done) => done.block === index);
	}

	function place(block: Block, index: number) {
		const held = drag();
		const moved = held?.block === index ? held.moved : 0;
		const left = held?.stretch ? block.at : draggedTo(block.at, moved, SCALE);
		const length = held?.stretch ? draggedTo(block.seconds, moved, SCALE) : block.seconds;

		return {
			left: `${left * SCALE}px`,
			...(block.kind === 'pause' ? { width: `${Math.max(length * SCALE, 12)}px` } : {}),
		};
	}

	return (
		<div class='recording'>
			<div class='console-row history-actions'>
				<Button
					size='sm'
					variant='secondary'
					disabled={!on()}
					title='Everything done on the phone since it started'
					onClick={() => void take()}
				>
					Take from history
				</Button>
				<label class='console-fire recording-open' data-variant='secondary' data-size='sm'>
					Open…
					<input
						type='file'
						accept='.toml'
						onChange={(event) => void openFile(event.currentTarget)}
					/>
				</label>
				<Show when={recording.blocks.length > 0}>
					<Button
						size='sm'
						variant='primary'
						disabled={!on()}
						onClick={() => void (playing() ? recording.stop() : recording.play())}
					>
						{playing() ? 'Stop' : 'Play'}
					</Button>
					<Button
						size='sm'
						variant='secondary'
						disabled={!recording.canUndo}
						onClick={() => void recording.undo()}
					>
						Undo
					</Button>
					<Button size='sm' variant='secondary' onClick={save}>
						Save
					</Button>
					<label class='recording-later'>
						<input
							type='checkbox'
							checked={later()}
							onChange={(event) => setLater(event.currentTarget.checked)}
						/>
						Move later blocks too
					</label>
				</Show>
			</div>
			<Show when={recording.problem}>
				<pre class='console-pre tests-error'>{recording.problem}</pre>
			</Show>
			<Show
				when={recording.blocks.length > 0}
				fallback={
					<div class='console-empty'>
						Do something on the phone, then take it from history to change its timing.
					</div>
				}
			>
				<div class='recording-strip'>
					<div class='recording-names'>
						<span class='recording-ruler' />
						<For each={TRACKS}>{({ label }) => <span>{label}</span>}</For>
					</div>
					<div class='recording-scroll'>
						<div
							class='recording-tracks'
							style={{ width: `${width()}px` }}
							onPointerDown={() => setChosen(null)}
						>
							<div class='recording-ruler'>
								<For each={marks()}>
									{(second) => (
										<span style={{ left: `${second * SCALE}px` }}>
											{second} s
										</span>
									)}
								</For>
							</div>
							<For each={TRACKS}>
								{({ track }) => (
									<div class='recording-track'>
										<For each={recording.blocks}>
											{(block, index) => (
												<Show when={block.track === track}>
													<button
														type='button'
														class={[
															'recording-block',
															`recording-${track}`,
															{
																chosen: chosen() === index(),
																done:
																	outcome(index())?.problem ===
																	null,
																failed: Boolean(
																	outcome(index())?.problem,
																),
															},
														]}
														style={place(block, index())}
														title={`${block.kind} ${block.label} at ${seconds(block.at)}`}
														onPointerDown={(event) =>
															begin(event, index(), false)
														}
														onPointerMove={(event) => {
															const held = drag();

															if (held) {
																setDrag({
																	...held,
																	moved:
																		event.clientX - held.from,
																});
															}
														}}
														onPointerUp={drop}
														onPointerCancel={() => setDrag(null)}
														onKeyDown={(event) => nudge(event, index())}
													>
														{block.kind} {block.label}
														<Show when={block.kind === 'pause'}>
															<span
																class='recording-handle'
																onPointerDown={(event) =>
																	begin(event, index(), true)
																}
															/>
														</Show>
													</button>
												</Show>
											)}
										</For>
									</div>
								)}
							</For>
							<Show when={recording.progress}>
								{(progress) => (
									<div
										class='recording-head'
										style={{ left: `${progress().at * SCALE}px` }}
									/>
								)}
							</Show>
						</div>
					</div>
				</div>
				<Show when={picked()}>
					{(block) => (
						<div class='console-row history-actions'>
							<code class='recording-what'>
								{block().kind} {block().label}
							</code>
							<label>
								at{' '}
								<input
									class='pg-input recording-at'
									type='number'
									min={0}
									step={0.1}
									value={block().at}
									onChange={(event) =>
										void recording.edit({
											kind: 'move',
											block: chosen() ?? 0,
											at: event.currentTarget.valueAsNumber || 0,
											later: later(),
										})
									}
								/>{' '}
								s
							</label>
							<Button size='sm' variant='secondary' onClick={copy}>
								Copy
							</Button>
							<Button size='sm' variant='secondary' onClick={remove}>
								Take out
							</Button>
							<Show when={outcome(chosen() ?? -1)?.problem}>
								{(problem) => <span class='timeline-error'>{problem()}</span>}
							</Show>
						</div>
					)}
				</Show>
			</Show>
		</div>
	);
}
