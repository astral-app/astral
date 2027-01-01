import { describe, expect, test } from 'bun:test';

import { SOURCE_MESSAGE, simulatorHtml, studioLink } from '../src/simulator-page';

async function unpacked(link: string): Promise<unknown> {
	const packed = link.split('#p=')[1] ?? '';
	const bytes = Buffer.from(packed.replaceAll('-', '+').replaceAll('_', '/'), 'base64');
	const text = await new Response(
		new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw')),
	).text();

	return JSON.parse(text);
}

const DEMO = {
	title: 'demo',
	source: 'require("lib.util")',
	modules: { 'lib/util.lua': 'return 1' },
	media: {},
};

describe('studioLink', () => {
	test('packs the plugin into the simulator page of the given studio', async () => {
		const link = await studioLink('/studio/phone', DEMO, 'http://localhost:5179/');

		expect(link.startsWith('http://localhost:5179/studio/phone#p=')).toBe(true);
		expect(await unpacked(link)).toEqual({
			title: DEMO.title,
			source: DEMO.source,
			modules: DEMO.modules,
		});
	});

	test('leaves pictures and sounds out of the address', async () => {
		const link = await studioLink('/studio', { ...DEMO, media: { 'icon.png': 'bmV3' } });

		expect(await unpacked(link)).not.toHaveProperty('media');
	});
});

describe('simulatorHtml', () => {
	test('frames only the studio and forwards source messages to it', () => {
		const html = simulatorHtml('https://astral.llc/studio/phone#p=abc', 'abc123');

		expect(html).toContain('frame-src https://astral.llc;');
		expect(html).toContain("script-src 'nonce-abc123'");
		expect(html).toContain('src="https://astral.llc/studio/phone#p=abc"');
		expect(html).toContain(`'${SOURCE_MESSAGE}'`);
		expect(html).toContain("postMessage(newest, 'https://astral.llc')");
	});
});
