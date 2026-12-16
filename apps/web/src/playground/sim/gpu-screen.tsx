import type { JSX } from '@solidjs/web';
import { For, Show, createEffect, createSignal } from 'solid-js';

import {
	phoenixDraw,
	type DrawScroller,
	type DrawScrolls,
	type DrawTarget,
	type PhoenixFrames,
	type PhoenixNode,
} from '~/playground/engine/preview';

import { scrollerAt } from './canvas-scroll';
import { createGpuPainter, type GpuPainter } from './gpu-painter';
import { GpuTargets } from './gpu-targets';

type GpuScreenProps = {
	tree: PhoenixNode;
	frames: PhoenixFrames;
	fallback: JSX.Element;
};

const SCROLL_EPSILON = 0.5;

function proxyStyle([x, y, width, height]: DrawScroller['viewport']): string {
	return `left:${x}px;top:${y}px;width:${width}px;height:${height}px`;
}

function spacerStyle(scroller: DrawScroller): string {
	const [, , width, height] = scroller.viewport;

	return `width:${width + scroller.max[0]}px;height:${height + scroller.max[1]}px`;
}

function settle(element: HTMLElement, [left, top]: DrawScroller['offset']) {
	if (Math.abs(element.scrollLeft - left) > SCROLL_EPSILON) {
		element.scrollLeft = left;
	}

	if (Math.abs(element.scrollTop - top) > SCROLL_EPSILON) {
		element.scrollTop = top;
	}
}

/**
 * Draws a laid-out node tree with WebGPU from core's draw list, falling back to the DOM when the GPU is unavailable.
 * Each scroller gets an invisible, really scrollable proxy element, so wheel input and code that scrolls DOM
 * elements (real screens' drag and fling) move the drawn content too.
 * @param props The tree, its frames and what to show without a GPU.
 * @returns The canvas, or the fallback.
 */
export function GpuScreen(props: GpuScreenProps) {
	const [canvas, setCanvas] = createSignal<HTMLCanvasElement>();
	const [painter, setPainter] = createSignal<GpuPainter>();
	const [failed, setFailed] = createSignal(false);
	const [scrolls, setScrolls] = createSignal<DrawScrolls>({});
	const [scrollers, setScrollers] = createSignal<DrawScroller[]>([]);
	const [targets, setTargets] = createSignal<DrawTarget[]>([]);
	const [drawnTree, setDrawnTree] = createSignal<PhoenixNode>();
	const proxies = new Map<string, HTMLElement>();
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

					setScrollers(drawing.scrollers);
					setDrawnTree(tree);
					setTargets(drawing.targets);
					gpu.paint(drawing.shapes, screen[2], screen[3]);

					for (const scroller of drawing.scrollers) {
						const proxy = proxies.get(scroller.path);

						if (proxy) {
							settle(proxy, scroller.offset);
						}
					}
				})
				.catch(() => setFailed(true));
		},
	);

	function recordScroll(path: string, element: HTMLElement) {
		const [left, top] = scrolls()[path] ?? [Number.NaN, Number.NaN];

		if (
			Math.abs(left - element.scrollLeft) <= SCROLL_EPSILON &&
			Math.abs(top - element.scrollTop) <= SCROLL_EPSILON
		) {
			return;
		}

		setScrolls((current) => ({ ...current, [path]: [element.scrollLeft, element.scrollTop] }));
	}

	function onWheel(event: WheelEvent) {
		const element = canvas();
		const bounds = element?.getBoundingClientRect();

		if (!element || !bounds?.width) {
			return;
		}

		const points = element.offsetWidth / bounds.width;
		const moveX = event.deltaX * points;
		const moveY = event.deltaY * points;
		const scroller = scrollerAt(
			scrollers(),
			(event.clientX - bounds.left) * points,
			(event.clientY - bounds.top) * points,
			moveX,
			moveY,
		);
		const proxy = scroller && proxies.get(scroller.path);

		if (!proxy) {
			return;
		}

		event.preventDefault();
		proxy.scrollLeft += moveX;
		proxy.scrollTop += moveY;
	}

	const size = () => {
		const screen = props.frames[''];

		return screen ? `width:${screen[2]}px;height:${screen[3]}px` : '';
	};

	return (
		<Show when={!failed()} fallback={props.fallback}>
			<div class='phoenix-gpu-screen' style={size()} onWheel={onWheel}>
				<canvas class='phoenix-gpu' ref={setCanvas} style={`${size()};display:block`} />
				<For each={scrollers()} keyed={(scroller) => scroller.path}>
					{(scroller) => (
						<div
							class='phoenix-gpu-scroller'
							style={proxyStyle(scroller().viewport)}
							ref={(element) => {
								proxies.set(scroller().path, element);
								requestAnimationFrame(() => settle(element, scroller().offset));
							}}
							onScroll={(event) => recordScroll(scroller().path, event.currentTarget)}
						>
							<div style={spacerStyle(scroller())} />
						</div>
					)}
				</For>
				<Show when={drawnTree()}>
					{(tree) => <GpuTargets tree={tree()} targets={targets()} />}
				</Show>
			</div>
		</Show>
	);
}
