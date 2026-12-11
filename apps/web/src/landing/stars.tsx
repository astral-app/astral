import './stars.css';

import { For } from 'solid-js';

type Star = { x: number; y: number; size: number; brightness: number };
type DotProps = { star: Star };

/**
 * A seeded random source, so the server and the browser place every star in the same spot.
 * @param seed The seed.
 * @returns A function returning numbers in [0, 1).
 */
function seeded(seed: number): () => number {
	let state = seed;

	return () => {
		state = (state + 0x6d2b79f5) | 0;
		let mixed = Math.imul(state ^ (state >>> 15), 1 | state);

		mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;

		return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
	};
}

/**
 * Scatters stars over the sky in percentages, so they spread with the viewport.
 * @param count How many.
 * @param seed The seed.
 * @param sizes The smallest and largest size in pixels.
 * @returns The stars.
 */
function scatter(count: number, seed: number, sizes: [number, number]): Star[] {
	const random = seeded(seed);

	return Array.from({ length: count }, () => ({
		x: random() * 100,
		y: random() * 100,
		size: sizes[0] + random() * (sizes[1] - sizes[0]),
		brightness: 0.45 + random() * 0.55,
	}));
}

// Far to near: many faint specks, fewer mid stars, a handful of big bright ones.
const layers = [scatter(70, 11, [1, 1.5]), scatter(34, 23, [1.8, 2.6]), scatter(14, 37, [3, 4.4])];

/**
 * One dot at its own place, size and brightness.
 * @param props The star.
 * @returns The dot.
 */
function Dot(props: DotProps) {
	return (
		<i
			class='star'
			style={{
				left: `${props.star.x}%`,
				top: `${props.star.y}%`,
				width: `${props.star.size}px`,
				height: `${props.star.size}px`,
				// Still, not shimmering: an opacity animation per star made each of the ~120 its own compositor layer,
				// which ran Android Chrome out of tile memory and left the hero half-painted.
				opacity: props.star.brightness,
			}}
		/>
	);
}

/**
 * The landing page's stars behind the hero: three layers flying out from the headline, lifted at different rates on scroll.
 * @returns The sky.
 */
export function StarSky() {
	return (
		<div class='stars' aria-hidden='true'>
			<For each={layers}>
				{(layer, index) => (
					<div
						class='star-layer'
						data-depth={index() + 1}
						style={{ '--depth': index() + 1 }}
					>
						<For each={layer}>{(star) => <Dot star={star} />}</For>
					</div>
				)}
			</For>
		</div>
	);
}
