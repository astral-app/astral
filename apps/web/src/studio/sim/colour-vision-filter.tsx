import { Show } from 'solid-js';

import { COLOUR_VISION_FILTER, colourVision, matrixValues } from './colour-vision';

/**
 * The SVG filter that shows the phone with the picked colour-vision difference.
 * @returns The filter, nothing for normal vision.
 */
export function ColourVisionFilter() {
	return (
		<Show when={colourVision() || undefined}>
			{(kind) => (
				<svg width='0' height='0' style={{ position: 'absolute' }} aria-hidden='true'>
					<filter id={COLOUR_VISION_FILTER} color-interpolation-filters='linearRGB'>
						<feColorMatrix type='matrix' values={matrixValues(kind()).join(' ')} />
					</filter>
				</svg>
			)}
		</Show>
	);
}
