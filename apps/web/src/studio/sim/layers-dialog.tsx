import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Show, createEffect, createSignal, onCleanup } from 'solid-js';

import {
	phoenixDraw,
	phoenixLayers,
	type Drawing,
	type PhoenixNode,
	type ScreenLayers,
	type Waste,
	type WastedShape,
} from '~/studio/engine/preview';
import { Button } from '~/ui';
import { createGpuPainter, type GpuPainter, type Offset, type Place } from './gpu-painter';
import { nodeName } from './node-names';
import { shownLayout } from './phone-layout';
import './layers-dialog.css';

const STAGE_HEIGHT = 480;
const DEGREES_PER_PIXEL = 0.4;
const STEEPEST = 80;
const RESTING_TURN: Offset = [-24, 38];
const RESTING_GAP = 26;
const WIDEST_GAP = 80;
const HOTTEST = 6;
const HEAT_HUE = 220;
const HEAT_ALPHA = 0.55;

type Sheet = {
	tree: PhoenixNode;
	drawing: Drawing;
	layers: ScreenLayers;
	size: [width: number, height: number];
};

type Plane = { sheet: Sheet; shapes: number[] };

type Shown = WastedShape & { sheet: Sheet; plane: number };

function reasonOf(why: Waste, { tree, layers }: Sheet): string {
	switch (why.kind) {
		case 'covered':
			return `covered by ${nodeName(tree, layers.paths[why.by] ?? '')}`;
		case 'clipped':
			return 'cut away by what holds it';
		case 'off_screen':
			return 'outside the screen';
		case 'clear':
			return 'has nothing to paint';
	}
}

async function takeApart(): Promise<Sheet[]> {
	return Promise.all(
		shownLayout().map(async ({ tree, frames }) => {
			const drawing = await phoenixDraw(tree, frames);
			const offsets = drawing.scrollers.map(({ offset }) => offset);
			const [, , width, height] = frames[''];

			return {
				tree,
				drawing,
				layers: await phoenixLayers(tree, frames, offsets),
				size: [width, height] as [number, number],
			};
		}),
	);
}

function planesOf(sheets: Sheet[]): Plane[] {
	return sheets.flatMap((sheet) => sheet.layers.planes.map((shapes) => ({ sheet, shapes })));
}

function wastedOf(sheets: Sheet[]): Shown[] {
	let below = 0;

	return sheets.flatMap((sheet) => {
		const { planes, wasted } = sheet.layers;
		const first = below;

		below += planes.length;

		return wasted.map((shape) => ({
			...shape,
			sheet,
			plane:
				first +
				Math.max(
					0,
					planes.findIndex((plane) => plane.includes(shape.shape)),
				),
		}));
	});
}

function paintHeat(canvas: HTMLCanvasElement, { heat }: ScreenLayers) {
	const context = canvas.getContext('2d');

	canvas.width = heat.columns;
	canvas.height = Math.ceil(heat.paints.length / heat.columns);

	heat.paints.forEach((paints, index) => {
		if (context && paints > 1) {
			const share = Math.min(1, (paints - 1) / (HOTTEST - 1));

			context.fillStyle = `hsl(${HEAT_HUE * (1 - share)} 90% 55% / ${HEAT_ALPHA})`;
			context.fillRect(index % heat.columns, Math.floor(index / heat.columns), 1, 1);
		}
	});
}

function PlaneCanvas(props: { plane: Plane; onFail: () => void }) {
	const [canvas, setCanvas] = createSignal<HTMLCanvasElement>();
	let painter: GpuPainter | undefined;
	let closed = false;

	onCleanup(() => {
		closed = true;
		painter?.destroy();
	});

	async function paint(element: HTMLCanvasElement) {
		const { sheet, shapes } = props.plane;
		const created = await createGpuPainter(element);

		if (closed || !created) {
			created?.destroy();

			if (!closed) {
				props.onFail();
			}

			return;
		}

		painter = created;
		painter.load(
			{ ...sheet.drawing, shapes: shapes.map((shape) => sheet.drawing.shapes[shape]) },
			sheet.size,
			sheet.drawing.scrollers.map(({ offset }): Place => [...offset, 0, 0]),
			[],
		);
	}

	createEffect(canvas, (element) => {
		if (element) {
			paint(element).catch((error: unknown) => {
				console.error('Failed to paint a layer of the phone:', error);
				props.onFail();
			});
		}
	});

	return <canvas ref={setCanvas} class='layers-canvas' />;
}

/**
 * Pulls the phone's screen apart into the planes it is painted from, with the places painted more than once
 * and the shapes nobody sees.
 * @param props Whether the dialog is open.
 * @returns The dialog.
 */
export function LayersDialog(props: { open: boolean; onOpenChange: (open: boolean) => void }) {
	const [sheets, setSheets] = createSignal<Sheet[]>([]);
	const [turn, setTurn] = createSignal<Offset>(RESTING_TURN);
	const [gap, setGap] = createSignal(RESTING_GAP);
	const [heated, setHeated] = createSignal(false);
	const [marked, setMarked] = createSignal(true);
	const [pointed, setPointed] = createSignal<Shown>();
	const [problem, setProblem] = createSignal<string>();
	const planes = () => planesOf(sheets());
	const wasted = () => wastedOf(sheets());
	const size = () => sheets()[0]?.size ?? [1, 1];
	const scale = () => STAGE_HEIGHT / size()[1];
	const overdraw = () => sheets().reduce((sum, sheet) => sum + sheet.layers.overdraw, 0);
	const depth = (plane: number) => (plane - (planes().length - 1) / 2) * gap();

	async function refresh() {
		setProblem(undefined);
		setPointed(undefined);

		try {
			setSheets(await takeApart());
		} catch (error) {
			setSheets([]);
			setProblem(error instanceof Error ? error.message : String(error));
		}
	}

	createEffect(
		() => props.open,
		(open) => {
			if (open) {
				void refresh();
			} else {
				setSheets([]);
			}
		},
	);

	function drag(event: PointerEvent & { currentTarget: HTMLElement }) {
		if (!event.currentTarget.hasPointerCapture(event.pointerId)) {
			return;
		}

		setTurn(([tilt, spin]) => [
			Math.max(-STEEPEST, Math.min(STEEPEST, tilt - event.movementY * DEGREES_PER_PIXEL)),
			spin + event.movementX * DEGREES_PER_PIXEL,
		]);
	}

	return (
		<Dialog open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog layers-dialog'>
				<DialogTitle class='ws-dialog-title'>Layers</DialogTitle>
				<DialogDescription class='ws-dialog-message'>
					{planes().length} layers, each place painted {overdraw().toFixed(1)} times on
					average, {wasted().length} shapes nobody sees. Drag to turn it. This is how the
					simulator paints the screen; Discord may skip more.
				</DialogDescription>
				<div class='layers-controls'>
					<label>
						Gap
						<input
							type='range'
							min='0'
							max={WIDEST_GAP}
							value={gap()}
							onInput={(event) => setGap(event.currentTarget.valueAsNumber)}
						/>
					</label>
					<label>
						<input
							type='checkbox'
							checked={heated()}
							onChange={(event) => setHeated(event.currentTarget.checked)}
						/>
						Overlaps
					</label>
					<label>
						<input
							type='checkbox'
							checked={marked()}
							onChange={(event) => setMarked(event.currentTarget.checked)}
						/>
						Wasted
					</label>
					<Button variant='secondary' size='sm' onClick={() => setTurn(RESTING_TURN)}>
						Reset view
					</Button>
					<Button variant='secondary' size='sm' onClick={() => void refresh()}>
						Refresh
					</Button>
				</div>
				<Show when={problem()}>
					{(message) => <p class='console-muted'>{message()}</p>}
				</Show>
				<div
					class='layers-stage'
					style={{ height: `${STAGE_HEIGHT}px` }}
					onPointerDown={(event) =>
						event.currentTarget.setPointerCapture(event.pointerId)
					}
					onPointerMove={drag}
				>
					<div
						class='layers-screen'
						style={{
							width: `${size()[0]}px`,
							height: `${size()[1]}px`,
							transform: `scale(${scale()}) rotateX(${turn()[0]}deg) rotateY(${turn()[1]}deg)`,
						}}
					>
						<For each={planes()}>
							{(plane, index) => (
								<div
									class='layers-plane'
									style={{ transform: `translateZ(${depth(index())}px)` }}
								>
									<PlaneCanvas
										plane={plane}
										onFail={() =>
											setProblem(
												'This browser could not open a canvas for every layer.',
											)
										}
									/>
									<Show when={marked()}>
										<For
											each={wasted().filter(
												({ plane: at, why }) =>
													at === index() && why.kind === 'covered',
											)}
										>
											{(shape) => (
												<i
													class={
														pointed()?.shape === shape.shape &&
														pointed()?.sheet === shape.sheet
															? 'layers-wasted pointed'
															: 'layers-wasted'
													}
													style={{
														left: `${shape.frame[0]}px`,
														top: `${shape.frame[1]}px`,
														width: `${shape.frame[2]}px`,
														height: `${shape.frame[3]}px`,
													}}
												/>
											)}
										</For>
									</Show>
								</div>
							)}
						</For>
						<Show when={heated()}>
							<For each={sheets()}>
								{(sheet) => (
									<canvas
										ref={(canvas) => paintHeat(canvas, sheet.layers)}
										class='layers-heat'
										style={{
											transform: `translateZ(${depth(planes().length)}px)`,
										}}
									/>
								)}
							</For>
						</Show>
					</div>
				</div>
				<Show when={wasted().length > 0}>
					<ul class='layers-list'>
						<For each={wasted()}>
							{(shape) => (
								<li
									onPointerEnter={() => setPointed(shape)}
									onPointerLeave={() => setPointed(undefined)}
								>
									<b title={shape.path}>
										{nodeName(shape.sheet.tree, shape.path)}
									</b>
									: {reasonOf(shape.why, shape.sheet)}
								</li>
							)}
						</For>
					</ul>
				</Show>
			</DialogContent>
		</Dialog>
	);
}
