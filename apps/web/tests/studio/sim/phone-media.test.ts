import { afterEach, expect, test } from 'bun:test';

import { cutMedia, mayLoad, onMediaBack, reachable } from '~/studio/sim/phone-media';

const PICTURE = 'https://author.example/seen.png';

afterEach(() => cutMedia(false));

test('an offline phone loads only what the page or the phone holds', () => {
	expect(reachable(PICTURE)).toBe(PICTURE);

	cutMedia(true);

	expect(reachable(PICTURE)).toBe('');
	expect(mayLoad(PICTURE)).toBe(false);

	for (const held of ['blob:https://astral.llc/1', 'data:image/png;base64,AA==', '/icon.svg']) {
		expect(reachable(held)).toBe(held);
		expect(mayLoad(held)).toBe(true);
	}
});

test('pictures are asked for again once the connection is back', () => {
	let asked = 0;

	onMediaBack(() => {
		asked += 1;
	});
	cutMedia(false);
	expect(asked).toBe(0);

	cutMedia(true);
	cutMedia(false);
	expect(asked).toBe(1);
});
