import './snow.css';

import { onSettled } from 'solid-js';

import { Snowfall } from './snowfall';

const LESS_MOTION = '(prefers-reduced-motion: reduce)';

/**
 * Snow trickling down over the studio, as crystals once you zoom in. It never takes a click, and it stays away while
 * the system asks for less motion.
 * @returns The snow.
 */
export function Snow() {
	let canvas: HTMLCanvasElement | undefined;

	onSettled(() => {
		const context = canvas?.getContext('2d');
		const lessMotion = matchMedia(LESS_MOTION);

		if (!canvas || !context) {
			return;
		}

		const snowfall = new Snowfall(canvas, context);

		function follow() {
			snowfall.stop();

			if (lessMotion.matches) {
				canvas?.getContext('2d')?.reset();
			} else {
				snowfall.start();
			}
		}

		follow();
		lessMotion.addEventListener('change', follow);

		return () => {
			lessMotion.removeEventListener('change', follow);
			snowfall.stop();
		};
	});

	return (
		<div class='pg-snow' aria-hidden='true'>
			<canvas ref={(element) => (canvas = element)} />
		</div>
	);
}
