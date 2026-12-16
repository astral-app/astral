import type { JSX } from '@solidjs/web';
import { Show, createEffect, createSignal } from 'solid-js';

import {
	phoenixDraw,
	type DrawScroller,
	type DrawScrolls,
	type PhoenixFrames,
	type PhoenixNode,
} from '~/playground/engine/preview';

import { scrolledBy, scrollerAt } from './canvas-scroll';
import { createGpuPainter, type GpuPainter } from './gpu-painter';

type GpuScreenProps = {
	tree: PhoenixNode;
	frames: PhoenixFrames;
	fallback: JSX.Element;
};

type Drag = { pointer: number; x: number; y: number };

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
	let scrollers: DrawScroller[] = [];
	let drag: Drag | undefined;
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
		drag = { pointer: event.pointerId, x: event.clientX, y: event.clientY };
		canvas()?.setPointerCapture(event.pointerId);
	}

	function onPointerMove(event: PointerEvent) {
		if (drag?.pointer !== event.pointerId) {
			return;
		}

		scrollAt(drag.x, drag.y, drag.x - event.clientX, drag.y - event.clientY);
		drag = { ...drag, x: event.clientX, y: event.clientY };
	}

	function onPointerUp(event: PointerEvent) {
		if (drag?.pointer === event.pointerId) {
			drag = undefined;
		}
	}

	const size = () => {
		const screen = props.frames[''];

		return screen
			? `width:${screen[2]}px;height:${screen[3]}px;display:block;touch-action:none`
			: 'display:block';
	};

	return (
		<Show when={!failed()} fallback={props.fallback}>
			<canvas
				class='phoenix-gpu'
				ref={setCanvas}
				style={size()}
				onWheel={onWheel}
				onPointerDown={onPointerDown}
				onPointerMove={onPointerMove}
				onPointerUp={onPointerUp}
				onPointerCancel={onPointerUp}
			/>
		</Show>
	);
}
