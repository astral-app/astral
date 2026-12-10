import { Show, createEffect, createSignal } from 'solid-js';
import type { Fit, Alignment } from '@rive-app/canvas';
import riveWasm from '@rive-app/canvas/rive.wasm?url';

import type { JsonObject, JsonValue } from '~/server/sync';

export type RiveViewProps = { props: JsonObject; style?: string };

const RIVE_NAME = /^rive_[a-z0-9_]+$/;

function riveSource(value: JsonValue | undefined): string | undefined {
	if (typeof value !== 'string') {
		return undefined;
	}

	const name = value.replace(/^res:\/\//, '');

	return RIVE_NAME.test(name) ? `/discord-rive/${name}.riv` : undefined;
}

function text(value: JsonValue | undefined): string | undefined {
	return typeof value === 'string' && value.length > 0 ? value : undefined;
}

function play(canvas: HTMLCanvasElement, src: string, props: JsonObject): () => void {
	let cleanup: (() => void) | undefined;
	let cancelled = false;

	import('@rive-app/canvas')
		.then(({ Rive, Layout, RuntimeLoader }) => {
			if (cancelled) {
				return;
			}

			RuntimeLoader.setWasmUrl(riveWasm);

			const instance: InstanceType<typeof Rive> = new Rive({
				src,
				canvas,
				artboard: text(props.artboard),
				stateMachines: text(props.stateMachine),
				autoplay: props.autoplay !== false,
				layout: new Layout({
					fit: text(props.fit) as Fit | undefined,
					alignment: text(props.alignment) as Alignment | undefined,
				}),
				onLoad: () => instance.resizeDrawingSurfaceToCanvas(),
				onLoadError: (error) =>
					console.error(`Failed to load the Rive animation ${src}:`, error),
			});

			cleanup = () => instance.cleanup();
		})
		.catch((error: Error) =>
			console.error(`Failed to load the Rive runtime for ${src}:`, error),
		);

	return () => {
		cancelled = true;
		cleanup?.();
	};
}

/**
 * Plays one of Discord's Rive animations a plugin inserted.
 * @param props The node's props and CSS.
 * @returns The canvas, or a placeholder for an animation the site does not have.
 */
export function RiveView(props: RiveViewProps) {
	const [canvas, setCanvas] = createSignal<HTMLCanvasElement>();
	const source = () => riveSource(props.props.src);

	createEffect(
		() => [canvas(), source()] as const,
		([target, src]) => (target && src ? play(target, src, props.props) : undefined),
	);

	return (
		<Show
			when={source()}
			fallback={
				<div class='insert-placeholder' style={props.style}>
					rive
				</div>
			}
		>
			<canvas class='phoenix-rive' style={props.style} ref={setCanvas} />
		</Show>
	);
}
