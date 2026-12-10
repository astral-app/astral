import { createEffect, createSignal } from 'solid-js';

type Animation = { destroy(): void };

export type LottieViewProps = { src: string; loop?: boolean; style?: string };

function play(container: HTMLElement, src: string, loop: boolean): () => void {
	let animation: Animation | undefined;
	let cancelled = false;

	import('lottie-web/build/player/lottie_light.js')
		.then(({ default: lottie }) => {
			if (cancelled) {
				return;
			}

			animation = lottie.loadAnimation({
				container,
				renderer: 'svg',
				loop,
				autoplay: true,
				path: src,
				rendererSettings: { preserveAspectRatio: 'xMidYMid slice' },
			});
		})
		.catch((error: Error) =>
			console.error(`Failed to load the Lottie animation ${src}:`, error),
		);

	return () => {
		cancelled = true;
		animation?.destroy();
	};
}

/**
 * Plays a Lottie animation a plugin inserted, behind the node's siblings.
 * @param props The animation's URL, whether it loops, and the node's CSS.
 * @returns The animation's host.
 */
export function LottieView(props: LottieViewProps) {
	const [host, setHost] = createSignal<HTMLDivElement>();

	createEffect(
		() => [host(), props.src, props.loop !== false] as const,
		([container, src, loop]) => (container && src ? play(container, src, loop) : undefined),
	);

	return <div class='phoenix-lottie' style={props.style} ref={setHost} />;
}
