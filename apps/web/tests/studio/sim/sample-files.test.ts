import { expect, test } from 'bun:test';
import { existsSync } from 'node:fs';
import { join } from 'node:path';

import { sampleFile } from '~/studio/sim/sample-files';

const PUBLIC = join(import.meta.dirname, '../../../public');
const CDN = 'https://cdn.discordapp.com/attachments/1/2';
const MEDIA = 'https://media.discordapp.net/attachments/1/2';

test.each([
	[`${CDN}/studio-photo.jpg`, '/samples/studio-photo.jpg'],
	[`${MEDIA}/studio-photo.jpg?format=webp&width=618`, '/samples/studio-photo.jpg'],
	[`${CDN}/studio-clip.mp4`, '/samples/studio-clip.mp4'],
	[`${MEDIA}/studio-clip.mp4?format=webp`, '/samples/studio-clip.jpg'],
	[`${CDN}/studio-voice-message.ogg`, '/samples/studio-voice-message.ogg'],
	['https://astral.llc/samples/studio-photo.jpg', '/samples/studio-photo.jpg'],
])('%s is the studio’s own file', (url, file) => {
	expect(sampleFile(url)).toBe(file);
	expect(existsSync(join(PUBLIC, file))).toBe(true);
});

test('other files keep their address', () => {
	expect(sampleFile(`${CDN}/photo.png`)).toBeUndefined();
	expect(sampleFile('https://example.com/attachments/1/2/studio-photo.jpg')).toBeUndefined();
	expect(sampleFile(`${CDN}/../studio-photo.jpg`)).toBeUndefined();
});
