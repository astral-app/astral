import './snow.css';

import { onSettled } from 'solid-js';

const FLAKES = {
	amount: 420,
	maxParticles: 600,
	size: [1.2, 4.2],
	fallSpeed: [16, 46],
	swingSpeed: [0.2, 0.7],
	amplitude: [8, 28],
	color: 'rgb(236 238 255 / 0.5)',
	dprCap: 2,
} as const;

/**
 * Snow trickling down over the studio. It never takes a click, and it rests while the tab is hidden or the system
 * asks for less motion.
 * @returns The snow.
 */
export function Snow() {
	let sky: HTMLDivElement | undefined;
	let canvas: HTMLCanvasElement | undefined;

	onSettled(() => {
		let melt: (() => void) | undefined;
		let gone = false;

		void import('snowfall-canvas').then(({ SnowfallCanvas }) => {
			if (gone || !sky || !canvas) {
				return;
			}

			const snowfall = new SnowfallCanvas({ container: sky, canvas, config: FLAKES });

			snowfall.start();
			melt = () => snowfall.destroy();
		});

		return () => {
			gone = true;
			melt?.();
		};
	});

	return (
		<div class='pg-snow' aria-hidden='true' ref={(element) => (sky = element)}>
			<canvas ref={(element) => (canvas = element)} />
		</div>
	);
}
