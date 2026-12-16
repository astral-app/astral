import { describe, expect, test } from 'bun:test';

import type { DrawClip, DrawScroller } from '~/playground/engine/preview';
import { layerOf, placeLayers } from '~/playground/sim/gpu-layers';

const list: DrawScroller = {
	path: '0',
	parent: null,
	order: 0,
	viewport: [0, 100, 200, 400],
	clip: null,
	offset: [0, 300],
	max: [0, 300],
};
const strip: DrawScroller = {
	path: '0.4',
	parent: 0,
	order: 1,
	viewport: [10, 50, 180, 100],
	clip: null,
	offset: [0, 0],
	max: [500, 0],
};

describe('placeLayers', () => {
	test('rests each scroller at its own offset', () => {
		const [screen, listed] = placeLayers([list], [], 2);

		expect(screen).toEqual({ shift: [0, 0], clip: null, mask: null });
		expect(listed).toEqual({ shift: [0, -200], clip: [0, 100, 200, 400], mask: null });
	});

	test('moves and clips a nested scroller with the one holding it', () => {
		const layers = placeLayers(
			[list, strip],
			[
				[0, 20],
				[30, 0],
			],
			2,
		);

		expect(layers[layerOf(1)]).toEqual({
			shift: [-20, 130],
			clip: [10, 130, 180, 100],
			mask: null,
		});
	});

	test('clips away a nested scroller that is scrolled out', () => {
		const layers = placeLayers([list, strip], [[0, 300]], 2);

		expect(layers[2]?.clip?.[3]).toBe(0);
	});

	test('lands shifts on whole device pixels', () => {
		const [, listed] = placeLayers([list], [[0, 10.3]], 2);

		expect(listed?.shift[1]).toBe(89.5);
	});

	test('rounds a nested scroller by the clip of the one holding it', () => {
		const clip = {
			frame: [0, 80, 200, 300],
			radii: [12, 12, 0, 0],
			hole: null,
		} satisfies DrawClip;
		const [, listed, nested] = placeLayers([{ ...list, clip }, strip], [], 2);

		expect(listed?.clip).toEqual([0, 100, 200, 280]);
		expect(listed?.mask).toEqual({ frame: [0, 80, 200, 300], radii: [12, 12, 0, 0] });
		expect(nested?.mask).toEqual(listed?.mask ?? null);
	});
});
