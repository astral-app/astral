import type { JSX } from '@solidjs/web';
import { Show, createEffect, createSignal, flush, onCleanup } from 'solid-js';

import {
	phoenixDraw,
	type DrawScroller,
	type Drawing,
	type PhoenixFrame,
	type PhoenixFrames,
	type PhoenixNode,
} from '~/studio/engine/preview';

import { drawnStretch, stretchOf } from './edge-stretch';
import { pullOf } from './list-bounce';
import {
	createGpuPainter,
	type GpuPainter,
	type Layer,
	type Offset,
	type Place,
} from './gpu-painter';
import { GpuTargets } from './gpu-targets';
import { GpuVideos } from './gpu-videos';
import { objectsOpen } from '~/studio/objects/object-picks';
import { arranging, inspecting, pickingColours } from './inspecting';
import { packFamily } from './label-runs';
import { rowsMovedBy } from './keep-rows';
import { lessMotion } from './less-motion';
import { createPageGlide } from './page-glide';
import { pagesOf, restingPage } from './page-snap';
import { afterPause } from './phone-window';
import { createWheelGlide } from './wheel-glide';
import { fadedNode, withFaded } from './pressed-node';
import type { Spoken } from './spoken';

type GpuScreenProps = {
	scene: string | undefined;
	tree: PhoenixNode;
	frames: PhoenixFrames;
	fallback: JSX.Element;
	painted?: (scene: string | undefined) => void;
	resting?: boolean;
	spoken?: Spoken;
};

type Drawn = {
	scene: string | undefined;
	tree: PhoenixNode;
	frames: PhoenixFrames;
	drawing: Drawing;
	width: number;
	height: number;
};

const SCROLL_EPSILON = 2;
const WHEEL_REST_MS = 250;

function close(left: Offset, right: Offset): boolean {
	return (
		Math.abs(left[0] - right[0]) <= SCROLL_EPSILON &&
		Math.abs(left[1] - right[1]) <= SCROLL_EPSILON
	);
}

function extentOf([x, y, width, height]: PhoenixFrame) {
	return { width: x + width, height: y + height };
}

function canMove(element: Element, [left, top]: Offset, deltaX: number, deltaY: number): boolean {
	return (
		(deltaX < 0 && left > 0) ||
		(deltaX > 0 && left < element.scrollWidth - element.clientWidth - 0.5) ||
		(deltaY < 0 && top > 0) ||
		(deltaY > 0 && top < element.scrollHeight - element.clientHeight - 0.5)
	);
}

/**
 * Draws a laid-out node tree with WebGPU from core's drawing, falling back to the DOM when the GPU is unavailable.
 * Each scroller gets an invisible, really scrollable element, so wheel input and code that scrolls DOM
 * elements (real screens' drag and fling) move the drawn content too, in the same frame.
 * @param props The tree, its frames and what to show without a GPU.
 * @returns The canvas, or the fallback.
 */
export function GpuScreen(props: GpuScreenProps) {
	const [canvas, setCanvas] = createSignal<HTMLCanvasElement>();
	const [painter, setPainter] = createSignal<GpuPainter>();
	const [failed, setFailed] = createSignal(false);
	const [drawn, setDrawn] = createSignal<Drawn>();
	const [editing, setEditing] = createSignal<ReadonlySet<string>>(new Set<string>());
	const [layers, setLayers] = createSignal<Layer[]>([]);
	const elements = new Map<string, HTMLElement>();
	const moved = new Map<string, Offset>();
	const wheel = createWheelGlide();
	const pager = createPageGlide();
	let disposed = false;
	let latest = 0;
	let stopWheelRest: (() => void) | undefined;

	onCleanup(() => {
		disposed = true;
		stopWheelRest?.();
		wheel.stop();
		pager.stop();
		painter()?.destroy();
	});

	createEffect(canvas, (element) => {
		if (!element || painter()) {
			return;
		}

		createGpuPainter(element)
			.then((created) => {
				if (disposed) {
					created?.destroy();
				} else if (created) {
					setPainter(() => created);
				} else {
					setFailed(true);
				}
			})
			.catch(() => setFailed(true));
	});

	createEffect(
		() =>
			[
				props.scene,
				props.tree,
				props.frames,
				fadedNode(),
				inspecting() || arranging() || pickingColours() || objectsOpen(),
				packFamily(),
			] as const,
		([scene, tree, frames, faded, inspected]) => {
			const screen = frames[''];

			if (!screen) {
				return;
			}

			const request = ++latest;

			phoenixDraw(faded === null ? tree : withFaded(tree, faded), frames, inspected)
				.then((drawing) => {
					if (request !== latest || disposed) {
						return;
					}

					if (drawn()?.scene !== scene) {
						moved.clear();
						setEditing(new Set<string>());
					} else {
						turnPages(drawn()?.drawing.scrollers ?? [], drawing.scrollers);
						keepRows({ tree, frames }, drawing.scrollers);
					}

					setDrawn({ scene, tree, frames, drawing, ...extentOf(screen) });
					flush();
				})
				.catch(() => setFailed(true));
		},
	);

	createEffect(
		() => [painter(), drawn(), editing()] as const,
		([gpu, shown, edited]) => {
			if (!gpu || !shown) {
				return;
			}

			const { scrollers } = shown.drawing;

			scrollers.forEach(settle);

			const resting = scrollers.map(placeOf);

			try {
				gpu.load(shown.drawing, [shown.width, shown.height], resting, [...edited]);
			} catch (error) {
				console.error('Failed to paint the phone with WebGPU:', error);
				setFailed(true);

				return;
			}

			setLayers(gpu.layers());
			props.painted?.(shown.scene);
		},
	);

	createEffect(
		() => [painter(), props.resting === true] as const,
		([gpu, resting]) => gpu?.rest(resting),
	);

	function edit(path: string, active: boolean) {
		setEditing((current) => {
			const next = new Set(current);

			if (active) {
				next.add(path);
			} else {
				next.delete(path);
			}

			return next;
		});
	}

	function turnPages(before: DrawScroller[], after: DrawScroller[]) {
		const still = lessMotion();

		for (const { path, offset } of after) {
			const shown = before.find((scroller) => scroller.path === path);
			const element = elements.get(path);

			if (!shown || !element || shown.offset[0] === offset[0]) {
				continue;
			}

			if (still) {
				moved.delete(path);
			} else {
				moved.set(path, [element.scrollLeft, element.scrollTop]);
				pager.turn(element, offset[0]);
			}
		}
	}

	function keepRows(after: Pick<Drawn, 'tree' | 'frames'>, scrollers: DrawScroller[]) {
		const before = drawn();

		for (const { path } of scrollers) {
			const offset = moved.get(path);

			if (before && offset) {
				moved.set(path, [
					offset[0],
					offset[1] + rowsMovedBy(before, after, path, offset[1]),
				]);
			}
		}
	}

	function settle(scroller: DrawScroller) {
		const element = elements.get(scroller.path);

		if (element && !pager.isTurning(element)) {
			const [left, top] = moved.get(scroller.path) ?? scroller.offset;

			element.scrollLeft = left;
			element.scrollTop = top;
		}
	}

	function offsetOf(scroller: DrawScroller): Offset {
		const element = elements.get(scroller.path);

		if (!element) {
			return scroller.offset;
		}

		const [x, y] = pullOf(element);

		return [element.scrollLeft + x, element.scrollTop + y];
	}

	function placeOf(scroller: DrawScroller): Place {
		const element = elements.get(scroller.path);
		const [x, y] = element ? stretchOf(element) : [0, 0];

		return [...offsetOf(scroller), drawnStretch(x), drawnStretch(y)];
	}

	function scrolled() {
		const scrollers = drawn()?.drawing.scrollers ?? [];
		const current = scrollers.map(offsetOf);

		scrollers.forEach((scroller, index) => {
			const offset = current[index]!;

			if (close(offset, scroller.offset)) {
				moved.delete(scroller.path);
			} else {
				moved.set(scroller.path, offset);
			}
		});
		painter()?.scroll(scrollers.map(placeOf));
		setLayers(painter()?.layers() ?? []);
	}

	function restOnPage(element: HTMLElement) {
		stopWheelRest?.();
		stopWheelRest = afterPause(() => {
			const paged = pagesOf(element);

			if (paged) {
				pager.turn(element, restingPage(paged, 0, 'ios'));
			}
		}, WHEEL_REST_MS);
	}

	function onWheel(event: WheelEvent & { currentTarget: HTMLElement }) {
		const root = event.currentTarget;
		const bounds = root.getBoundingClientRect();

		if (!bounds.width) {
			return;
		}

		const points = root.offsetWidth / bounds.width;
		const moveX = event.deltaX * points;
		const moveY = event.deltaY * points;
		const element = root.ownerDocument
			.elementsFromPoint(event.clientX, event.clientY)
			.find(
				(hit): hit is HTMLElement =>
					hit instanceof HTMLElement &&
					root.contains(hit) &&
					hit.classList.contains('phoenix-gpu-scroller') &&
					canMove(hit, wheel.headingOf(hit), moveX, moveY),
			);

		if (element) {
			event.preventDefault();
			wheel.push(element, moveX, moveY);
			restOnPage(element);
		}
	}

	const size = () => {
		const screen = props.frames[''];

		if (!screen) {
			return '';
		}

		const { width, height } = extentOf(screen);

		return `width:${width}px;height:${height}px`;
	};

	return (
		<Show when={!failed()} fallback={props.fallback}>
			<div class='phoenix-gpu-screen' style={size()} onWheel={onWheel}>
				<Show when={drawn()}>
					{(shown) => (
						<GpuVideos
							tree={shown().tree}
							drawing={shown().drawing}
							layers={layers()}
							resting={props.resting === true}
						/>
					)}
				</Show>
				<canvas
					aria-hidden='true'
					class='phoenix-gpu'
					ref={setCanvas}
					style={`${size()};display:block`}
				/>
				<Show when={drawn()}>
					{(shown) => (
						<GpuTargets
							scene={shown().scene}
							tree={shown().tree}
							drawing={shown().drawing}
							scroller={null}
							spoken={props.spoken}
							mounted={(path, element) => elements.set(path, element)}
							scrolled={scrolled}
							edit={edit}
						/>
					)}
				</Show>
			</div>
		</Show>
	);
}
