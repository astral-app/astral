import type { JSX } from '@solidjs/web';
import { Show, createEffect, createSignal } from 'solid-js';

import {
	phoenixDraw,
	type DrawScroller,
	type DrawScrolls,
	type DrawTarget,
	type PhoenixFrames,
	type PhoenixNode,
} from '~/playground/engine/preview';

import { scrolledBy, scrollerAt } from './canvas-scroll';
import { createGpuPainter, type GpuPainter } from './gpu-painter';
import { GpuTargets } from './gpu-targets';

type GpuScreenProps = {
	tree: PhoenixNode;
	frames: PhoenixFrames;
	fallback: JSX.Element;
};

type Drag = { pointer: number; x: number; y: number; moved: number };

const DRAG_SLOP = 4;

/**
 * Draws a laid-out node tree with WebGPU from core's draw list, falling back to the DOM when the GPU is unavailable.
 * Wheel and drag input scroll the innermost scroller under the pointer.
 * @param props The tree, its frames and what to show without a GPU.
 * @returns The canvas, or the fallback.
 */
export function GpuScreen(props: GpuScreenProps) {
	const [canvas, setCanvas] = createSignal<HTMLCanvasElement>();
	const [painter, setPainter] = createSignal<GpuPainter>();
	const [failed, setFailed] = createSignal(false);
	const [scrolls, setScrolls] = createSignal<DrawScrolls>({});
	const [targets, setTargets] = createSignal<DrawTarget[]>([]);
	const [drawnTree, setDrawnTree] = createSignal<PhoenixNode>();
	let scrollers: DrawScroller[] = [];
	let drag: Drag | undefined;
	let dragged = false;
	let latest = 0;

	createEffect(canvas, (element) => {
		if (!element || painter()) {
			return;
		}

		createGpuPainter(element)
			.then((created) => (created ? setPainter(() => created) : setFailed(true)))
			.catch(() => setFailed(true));
	});

	createEffect(
		() => [painter(), props.tree, props.frames, scrolls()] as const,
		([gpu, tree, frames, offsets]) => {
			const screen = frames[''];

			if (!gpu || !screen) {
				return;
			}

			const request = ++latest;

			phoenixDraw(tree, frames, offsets)
				.then((drawing) => {
					if (request !== latest) {
						return;
					}

					scrollers = drawing.scrollers;
					setDrawnTree(tree);
					setTargets(drawing.targets);
					gpu.paint(drawing.shapes, screen[2], screen[3]);
				})
				.catch(() => setFailed(true));
		},
	);

	function scrollAt(clientX: number, clientY: number, deltaX: number, deltaY: number): boolean {
		const element = canvas();
		const bounds = element?.getBoundingClientRect();

		if (!element || !bounds?.width) {
			return false;
		}

		const points = element.offsetWidth / bounds.width;
		const moveX = deltaX * points;
		const moveY = deltaY * points;
		const x = (clientX - bounds.left) * points;
		const y = (clientY - bounds.top) * points;
		const scroller = scrollerAt(scrollers, x, y, moveX, moveY);

		if (!scroller) {
			return false;
		}

		const next = scrolledBy(scrolls(), scroller, moveX, moveY);
		scroller.offset = next[scroller.path] ?? scroller.offset;
		setScrolls(next);

		return true;
	}

	function onWheel(event: WheelEvent) {
		if (scrollAt(event.clientX, event.clientY, event.deltaX, event.deltaY)) {
			event.preventDefault();
		}
	}

	function onPointerDown(event: PointerEvent) {
		if (event.target instanceof HTMLInputElement) {
			return;
		}

		drag = { pointer: event.pointerId, x: event.clientX, y: event.clientY, moved: 0 };
	}

	function onPointerMove(event: PointerEvent) {
		if (drag?.pointer !== event.pointerId) {
			return;
		}

		const moveX = drag.x - event.clientX;
		const moveY = drag.y - event.clientY;
		const moved = drag.moved + Math.abs(moveX) + Math.abs(moveY);

		if (moved > DRAG_SLOP) {
			scrollAt(drag.x, drag.y, moveX, moveY);
			drag = { ...drag, x: event.clientX, y: event.clientY, moved };
		} else {
			drag = { ...drag, moved };
		}
	}

	function onPointerUp(event: PointerEvent) {
		if (drag?.pointer === event.pointerId) {
			dragged = drag.moved > DRAG_SLOP;
			drag = undefined;
		}
	}

	function swallowDragClick(event: MouseEvent) {
		if (dragged) {
			dragged = false;
			event.stopPropagation();
		}
	}

	const size = () => {
		const screen = props.frames[''];

		return screen ? `width:${screen[2]}px;height:${screen[3]}px` : '';
	};

	return (
		<Show when={!failed()} fallback={props.fallback}>
			<div
				class='phoenix-gpu-screen'
				style={size()}
				onWheel={onWheel}
				onPointerDown={onPointerDown}
				onPointerMove={onPointerMove}
				onPointerUp={onPointerUp}
				onPointerCancel={onPointerUp}
				onClick={swallowDragClick}
			>
				<canvas class='phoenix-gpu' ref={setCanvas} style={`${size()};display:block`} />
				<Show when={drawnTree()}>
					{(tree) => <GpuTargets tree={tree()} targets={targets()} />}
				</Show>
			</div>
		</Show>
	);
}
