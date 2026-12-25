import { expect, test } from 'bun:test';

import { voiceSource } from '~/studio/sim/voice-player';

const SAMPLE = 'https://astral.llc/samples/studio-voice-message.ogg';
const OTHER = 'https://cdn.discordapp.com/attachments/1/2/voice-message.ogg';

test('the sample voice message is played from the studio itself', () => {
	expect(voiceSource(SAMPLE, true)).toBe('/samples/studio-voice-message.ogg');
});

test('a browser without Ogg gets the sample as M4A', () => {
	expect(voiceSource(SAMPLE, false)).toBe('/samples/studio-voice-message.m4a');
});

test('other recordings are played from where they are', () => {
	expect(voiceSource(OTHER, false)).toBe(OTHER);
});
