import { For, Show, createEffect, createMemo, createSignal, onCleanup } from 'solid-js';

import { elementBranches, type ElementBranch } from '~/studio/elements/element-recorder';
import { type MotionCall, motionCalls, motionWrite } from '~/studio/engine/tools';
import type { Session } from '~/studio/session';
import { Button } from '~/ui';

import {
	ARRIVAL,
	DEFAULT_SPRING,
	REST,
	atSpeed,
	between,
	curveOf,
	handleOf,
	shareAt,
	springThrough,
	type FullSpring,
	type Pose,
} from './springs';

type MotionPanelProps = {
	session: Session;
	reveal: (line: number) => void;
	write: (text: string) => void;
};
type Side = 'from' | 'to';
type Drag = { part: Side | 'curve'; x: number; y: number; motion: MotionCall['motion'] };
type Place = { id: string; node: number };

const STAGE = { width: 184, height: 140 };
const CURVE = { width: 184, height: 140, base: 125, top: 50 };
const SHORTEST_CURVE = 0.6;
const MOVED = 'astral moved it';
const PAUSE_SECONDS = 0.6;
const SPEEDS = [1, 0.5, 0.25, 0.1];
const SIDES: { side: Side; label: string }[] = [
	{ side: 'from', label: 'Start' },
	{ side: 'to', label: 'End' },
];
const VALUES: { name: keyof Pose; label: string; step: number }[] = [
	{ name: 'translate_x', label: 'x', step: 1 },
	{ name: 'translate_y', label: 'y', step: 1 },
	{ name: 'scale', label: 'Scale', step: 0.05 },
	{ name: 'rotation', label: 'Turn', step: 5 },
	{ name: 'opacity', label: 'Opacity', step: 0.1 },
];

function look(pose: Pose): Record<string, string> {
	return {
		transform: `translate(${pose.translate_x}px, ${pose.translate_y}px) rotate(${pose.rotation}deg) scale(${pose.scale})`,
		opacity: String(pose.opacity),
	};
}

function places(branches: readonly ElementBranch[]): Place[] {
	return branches.flatMap((branch) => [
		...(branch.id ? [{ id: branch.id, node: branch.node }] : []),
		...places(branch.children),
	]);
}

function refusalIn(answer: string): string {
	return answer.includes(MOVED) ? '' : (/"text":"([^"]+)"/.exec(answer)?.[1] ?? answer);
}

function luaTable(values: object): string {
	return `{ ${Object.entries(values)
		.map(([name, value]) => `${name} = ${Number(value)}`)
		.join(', ')} }`;
}

/**
 * Shapes an animation by hand: its start and end by dragging a card, its timing by dragging the curve.
 * @param props The session, and how to show a line and change the code.
 * @returns The panel.
 */
export function MotionPanel(props: MotionPanelProps) {
	const [chosen, setChosen] = createSignal(0);
	const [draft, setDraft] = createSignal<MotionCall['motion'] | null>(null);
	const [drag, setDrag] = createSignal<Drag | null>(null);
	const [speed, setSpeed] = createSignal(1);
	const [clock, setClock] = createSignal(0);
	const [view, setView] = createSignal('');
	const [problem, setProblem] = createSignal('');
	const calls = createMemo(() => motionCalls(props.session.source));
	const call = createMemo<MotionCall | undefined>(() => calls()[chosen()] ?? calls()[0]);
	const motion = createMemo(() => draft() ?? call()?.motion ?? { from: {}, to: {}, spring: {} });
	const spring = createMemo<FullSpring>(() => ({ ...DEFAULT_SPRING, ...motion().spring }));
	const start = (values: MotionCall['motion']) =>
		call()?.arrives && Object.keys(values.from).length === 0 ? ARRIVAL : values.from;
	const from = createMemo<Pose>(() => ({ ...REST, ...start(motion()) }));
	const to = createMemo<Pose>(() => (call()?.arrives ? REST : { ...REST, ...motion().to }));
	const curve = createMemo(() => curveOf(spring()));
	const length = createMemo(() => curve().at(-1)?.seconds ?? 0);
	const span = createMemo(() => Math.max(SHORTEST_CURVE, length()));
	const seconds = createMemo(() => {
		const round = length() + PAUSE_SECONDS;

		return Math.min((clock() * speed()) % round, length());
	});
	const pose = createMemo(() => between(from(), to(), shareAt(spring(), seconds())));
	const views = createMemo(() => {
		const frame = props.session.control.phone.frame;

		const found = frame ? places(elementBranches(frame.tree)) : [];

		return [...new Map(found.map((place) => [place.id, place])).values()].toReversed();
	});
	const began = performance.now();
	let drawing = requestAnimationFrame(function draw() {
		setClock((performance.now() - began) / 1000);
		drawing = requestAnimationFrame(draw);
	});
	let repeating = 0;

	onCleanup(() => {
		cancelAnimationFrame(drawing);
		clearTimeout(repeating);
	});

	const curveX = (at: number) => (at / span()) * CURVE.width;
	const curveY = (share: number) => CURVE.base - share * (CURVE.base - CURVE.top);
	const isComputed = (name: string) => {
		const computed = call()?.computed ?? [];

		return computed.includes(name) || computed.includes(name.split('.')[0]);
	};

	function save(next: MotionCall['motion']) {
		const place = calls().indexOf(call() as MotionCall);

		setDraft(null);

		if (place >= 0) {
			props.write(motionWrite({ source: props.session.source, call: place, motion: next }));
		}
	}

	function withValue(
		current: MotionCall['motion'],
		side: Side,
		values: Partial<Pose>,
	): MotionCall['motion'] {
		const before = side === 'from' ? start(current) : current.to;

		return { ...current, [side]: { ...before, ...values } };
	}

	function begin(event: PointerEvent, part: Drag['part']) {
		event.preventDefault();
		(event.currentTarget as Element).setPointerCapture(event.pointerId);
		setDrag({ part, x: event.clientX, y: event.clientY, motion: motion() });
	}

	function move(event: PointerEvent) {
		const held = drag();

		if (!held) {
			return;
		}

		const right = event.clientX - held.x;
		const down = event.clientY - held.y;

		if (held.part === 'curve') {
			const start = handleOf({ ...DEFAULT_SPRING, ...held.motion.spring });
			const { stiffness, damping } = springThrough(
				{
					seconds: start.seconds + (right / CURVE.width) * span(),
					share: start.share - down / (CURVE.base - CURVE.top),
				},
				spring().mass,
			);

			setDraft({ ...held.motion, spring: { ...held.motion.spring, stiffness, damping } });
			return;
		}

		const values = {
			...REST,
			...(held.part === 'from' ? start(held.motion) : held.motion.to),
		};

		setDraft(
			withValue(held.motion, held.part, {
				translate_x: Math.round(values.translate_x + right),
				translate_y: Math.round(values.translate_y + down),
			}),
		);
	}

	function drop() {
		const shaped = draft();

		setDrag(null);

		if (shaped) {
			save(shaped);
		}
	}

	async function repeat() {
		clearTimeout(repeating);
		const node = views().find((place) => place.id === view())?.node;

		if (node === undefined) {
			return;
		}

		const played = atSpeed(spring(), speed());
		const code = `local moved, why = astral.ui.animate(${node}, ${luaTable(to())}, ${luaTable(played)}, ${luaTable(from())}) return moved and "${MOVED}" or why`;
		const answer = await props.session.control
			.evalShapes(code)
			.catch((error: unknown) => `error: ${String(error)}`);

		setProblem(refusalIn(answer));

		if (view()) {
			repeating = window.setTimeout(
				() => void repeat(),
				((length() + PAUSE_SECONDS) / speed()) * 1000,
			);
		}
	}

	createEffect(view, (picked) => {
		clearTimeout(repeating);
		setProblem('');

		if (picked) {
			void repeat();
		}
	});

	return (
		<Show
			when={call()}
			fallback={
				<div class='console-empty'>
					Call astral.ui.animate or astral.ui.entrance, then shape the movement here.
				</div>
			}
		>
			{(current) => (
				<div class='motion'>
					<div class='console-row history-actions'>
						<select
							class='pg-input'
							aria-label='Animation'
							value={String(calls().indexOf(current()))}
							onChange={(event) => {
								setDraft(null);
								setChosen(Number(event.currentTarget.value));
							}}
						>
							<For each={calls()}>
								{(entry, index) => (
									<option value={String(index())}>
										Line {entry.line}: {entry.what}
									</option>
								)}
							</For>
						</select>
						<Button
							size='sm'
							variant='secondary'
							onClick={() => props.reveal(current().line)}
						>
							Show code
						</Button>
						<select
							class='pg-input'
							aria-label='Speed'
							value={String(speed())}
							onChange={(event) => setSpeed(Number(event.currentTarget.value))}
						>
							<For each={SPEEDS}>
								{(value) => (
									<option value={String(value)}>{value * 100}% speed</option>
								)}
							</For>
						</select>
						<select
							class='pg-input motion-view'
							aria-label='View on the phone'
							value={view()}
							onChange={(event) => setView(event.currentTarget.value)}
						>
							<option value=''>Only here</option>
							<For each={views()}>
								{(place) => (
									<option value={place.id} selected={view() === place.id}>
										{place.id}
									</option>
								)}
							</For>
						</select>
					</div>
					<Show when={problem()}>
						<div class='console-row timeline-error'>{problem()}</div>
					</Show>
					<div class='motion-boards'>
						<div
							class='motion-stage'
							style={{ width: `${STAGE.width}px`, height: `${STAGE.height}px` }}
						>
							<For each={SIDES}>
								{({ side, label }) => (
									<div
										class={[
											'motion-card',
											'motion-ghost',
											{ fixed: side === 'to' && current().arrives },
										]}
										style={look({
											...(side === 'from' ? from() : to()),
											opacity: 1,
										})}
										onPointerDown={(event) => {
											if (side === 'from' || !current().arrives) {
												begin(event, side);
											}
										}}
										onPointerMove={move}
										onPointerUp={drop}
									>
										{label}
									</div>
								)}
							</For>
							<div class='motion-card motion-live' style={look(pose())} />
						</div>
						<svg
							class='motion-curve'
							width={CURVE.width}
							height={CURVE.height}
							viewBox={`0 0 ${CURVE.width} ${CURVE.height}`}
						>
							<line x1={0} x2={CURVE.width} y1={curveY(1)} y2={curveY(1)} />
							<polyline
								points={curve()
									.map(
										(point) =>
											`${curveX(point.seconds).toFixed(1)},${curveY(point.share).toFixed(1)}`,
									)
									.join(' ')}
							/>
							<line
								class='motion-now'
								x1={curveX(seconds())}
								x2={curveX(seconds())}
								y1={0}
								y2={CURVE.height}
							/>
							<circle
								cx={curveX(handleOf(spring()).seconds)}
								cy={curveY(handleOf(spring()).share)}
								r={8}
								onPointerDown={(event) => begin(event, 'curve')}
								onPointerMove={move}
								onPointerUp={drop}
							/>
						</svg>
						<div class='motion-values'>
							<For
								each={SIDES.filter(
									({ side }) => side === 'from' || !current().arrives,
								)}
							>
								{({ side, label }) => (
									<fieldset>
										<legend>{label}</legend>
										<For each={VALUES}>
											{({ name, label: title, step }) => (
												<label>
													{title}
													<input
														class='pg-input'
														type='number'
														step={step}
														disabled={isComputed(`${side}.${name}`)}
														value={
															(side === 'from' ? from() : to())[name]
														}
														onChange={(event) =>
															save(
																withValue(motion(), side, {
																	[name]:
																		event.currentTarget
																			.valueAsNumber || 0,
																}),
															)
														}
													/>
												</label>
											)}
										</For>
									</fieldset>
								)}
							</For>
							<code>
								stiffness {spring().stiffness}, damping {spring().damping},{' '}
								{length().toFixed(2)} s
							</code>
						</div>
					</div>
				</div>
			)}
		</Show>
	);
}
