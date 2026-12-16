import type { JSX } from '@solidjs/web';
import { Show, createEffect, createSignal } from 'solid-js';

import { phoenixDraw, type PhoenixFrames, type PhoenixNode } from '~/playground/engine/preview';

import { createGpuPainter, type GpuPainter } from './gpu-painter';

type GpuScreenProps = {
	tree: PhoenixNode;
	frames: PhoenixFrames;
	fallback: JSX.Element;
};

/**
 * Draws a laid-out node tree with WebGPU from core's draw list, falling back to the DOM when the GPU is unavailable.
 * @param props The tree, its frames and what to show without a GPU.
 * @returns The canvas, or the fallback.
 */
export function GpuScreen(props: GpuScreenProps) {
	const [canvas, setCanvas] = createSignal<HTMLCanvasElement>();
	const [painter, setPainter] = createSignal<GpuPainter>();
	const [failed, setFailed] = createSignal(false);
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
		() => [painter(), props.tree, props.frames] as const,
		([gpu, tree, frames]) => {
			const screen = frames[''];

			if (!gpu || !screen) {
				return;
			}

			const request = ++latest;

			phoenixDraw(tree, frames)
				.then((shapes) => request === latest && gpu.paint(shapes, screen[2], screen[3]))
				.catch(() => setFailed(true));
		},
	);

	const size = () => {
		const screen = props.frames[''];

		return screen
			? `width:${screen[2]}px;height:${screen[3]}px;display:block`
			: 'display:block';
	};

	return (
		<Show when={!failed()} fallback={props.fallback}>
			<canvas class='phoenix-gpu' ref={setCanvas} style={size()} />
		</Show>
	);
}
