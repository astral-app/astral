import { requestFrame } from './phone-window';
import { createEffect, createSignal } from 'solid-js';

import { lottieFrame, lottieLoad, type LoadedLottie } from '../engine/preview';

export type LottieViewProps = { src: string; loop?: boolean; still?: boolean; style?: string };

const MAX_SIDE = 1024;
const HOLDS_LOTTIE = 'data-holds-lottie';

function coverSize(animation: LoadedLottie, box: DOMRect): [number, number] {
	const ratio = Math.min(window.devicePixelRatio || 1, 2);
	const scale = Math.max(box.width / animation.width, box.height / animation.height) * ratio;
	const fit = Math.min(1, MAX_SIDE / Math.max(animation.width * scale, animation.height * scale));

	return [
		Math.max(1, Math.round(animation.width * scale * fit)),
		Math.max(1, Math.round(animation.height * scale * fit)),
	];
}

function frameAt(animation: LoadedLottie, elapsed: number, loop: boolean): number {
	const length = animation.end - animation.start;
	const played = (elapsed / 1000) * animation.rate;

	return animation.start + (loop ? played % length : Math.min(played, length - 1));
}

function play(image: HTMLImageElement, src: string, loop: boolean, still: boolean): () => void {
	let cancelled = false;

	async function run() {
		const response = await fetch(src);
		const animation = await lottieLoad(new Uint8Array(await response.arrayBuffer()));
		const began = performance.now();

		while (!cancelled) {
			const elapsed = performance.now() - began;
			const [width, height] = coverSize(animation, image.getBoundingClientRect());
			const png = await lottieFrame(
				animation.id,
				frameAt(animation, elapsed, loop),
				width,
				height,
			);

			if (cancelled) {
				return;
			}

			image.src = `data:image/png;base64,${png}`;

			if (
				still ||
				(!loop && elapsed / 1000 >= (animation.end - animation.start) / animation.rate)
			) {
				return;
			}

			await new Promise((resolve) => requestFrame(resolve));
		}
	}

	run().catch((error: Error) =>
		console.error(`Failed to load the Lottie animation ${src}:`, error),
	);

	return () => {
		cancelled = true;
	};
}

function playWhenSeen(image: HTMLImageElement, start: () => () => void): () => void {
	let stop: (() => void) | undefined;
	const watcher = new IntersectionObserver(([entry]) => {
		if (entry?.isIntersecting) {
			stop ??= start();
		} else {
			stop?.();
			stop = undefined;
		}
	});

	watcher.observe(image);

	return () => {
		watcher.disconnect();
		stop?.();
	};
}

function isolateParent(element: HTMLImageElement): (() => void) | undefined {
	const parent = element.parentElement;

	if (!parent) {
		return undefined;
	}

	parent.toggleAttribute(HOLDS_LOTTIE, true);

	return () => parent.toggleAttribute(HOLDS_LOTTIE, false);
}

/**
 * Plays a Lottie animation a plugin inserted, behind the node's siblings, drawn by the engine's Rust renderer.
 * @param props The animation's URL, whether it loops or stays on its first frame, and the node's CSS.
 * @returns The animation's host.
 */
export function LottieView(props: LottieViewProps) {
	const [image, setImage] = createSignal<HTMLImageElement>();

	createEffect(
		() => [image(), props.src, props.loop !== false, props.still === true] as const,
		([element, src, loop, still]) =>
			element && src
				? playWhenSeen(element, () => play(element, src, loop, still))
				: undefined,
	);

	createEffect(image, (element) => (element ? isolateParent(element) : undefined));

	return (
		<img
			class='phoenix-lottie'
			style={`${props.style ?? ''};object-fit:cover`}
			alt=''
			ref={setImage}
		/>
	);
}
