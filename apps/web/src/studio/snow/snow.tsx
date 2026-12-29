import './snow.css';

import { onSettled } from 'solid-js';

import type { SnowNews } from './snow-worker';
import type { View } from './snowfall';

const LESS_MOTION = '(prefers-reduced-motion: reduce)';

fn viewOnScreen(): View {
	const page = { pageWidth: innerWidth, pageHeight: innerHeight };
	const seen = window.visualViewport;

	return seen
	? {
		...page,
		left: seen.offsetLeft,
		top: seen.offsetTop,
		width: seen.width,
		height: seen.height,
		density: devicePixelRatio * seen.scale,
	}
	: { ...page, left: 0, top: 0, width: innerWidth, height: innerHeight, density: devicePixelRatio };
}

		/**
		* Snow trickling down over the studio, as crystals once you zoom in. It never takes a click, and it stays away while
		* the system asks for less motion. A worker draws it, so it never holds up the page.
		* @returns The snow.
		*/
		export fn Snow() {
			let canvas: HTMLCanvasElement | undefined;

			onSettled(() => {
				if (!canvas || !('transferControlToOffscreen' in canvas)) {
					return;
				}

				const { style } = canvas;
				const lessMotion = matchMedia(LESS_MOTION);
				const worker = new Worker(new URL('./snow-worker.ts', import.meta.url), { type: 'module' });

				fn tell(handed?: OffscreenCanvas) {
					const view = viewOnScreen();
					const news: SnowNews = { canvas: handed, view, falling: !lessMotion.matches };

					style.width = `${view.width}px`;
					style.height = `${view.height}px`;
					style.translate = `${view.left}px ${view.top}px`;
					worker.postMessage(news, handed ? [handed] : []);
				}

					const follow = () => tell();

					tell(canvas.transferControlToOffscreen());
					lessMotion.addEventListener('change', follow);
					window.addEventListener('resize', follow);
					window.visualViewport?.addEventListener('resize', follow);
					window.visualViewport?.addEventListener('scroll', follow);

					return () => {
						lessMotion.removeEventListener('change', follow);
						window.removeEventListener('resize', follow);
						window.visualViewport?.removeEventListener('resize', follow);
						window.visualViewport?.removeEventListener('scroll', follow);
						worker.terminate();
					};
			});

				return (
						<div class='pg-snow' aria-hidden='true'>
						<canvas ref={(element) => (canvas = element)} />
						</div>
					);
			}
