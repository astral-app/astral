import { afterEach, beforeEach, expect, test } from 'bun:test';

import { PhoneSounds } from '~/studio/sim/phone-sounds';

class Utterance extends EventTarget {
	constructor(readonly text: string) {
		super();
	}
}

const spoken: string[] = [];
let current: Utterance | undefined;

function audio() {
	const sound = {
		ended: false,
		paused: false,
		play: async () => undefined,
		pause() {
			sound.paused = true;
		},
	};

	return sound as unknown as HTMLAudioElement;
}

beforeEach(() => {
	Object.assign(globalThis, {
		SpeechSynthesisUtterance: Utterance,
		speechSynthesis: {
			speak(utterance: Utterance) {
				current = utterance;
				spoken.push(utterance.text);
			},
			cancel() {
				current?.dispatchEvent(new Event('error'));
			},
		},
	});
	spoken.length = 0;
});

afterEach(() => {
	Reflect.deleteProperty(globalThis, 'SpeechSynthesisUtterance');
	Reflect.deleteProperty(globalThis, 'speechSynthesis');
});

test('a stop ends only the sounds of its addon', async () => {
	const sounds = new PhoneSounds();
	const [pack, first, second] = [audio(), audio(), audio()];

	await sounds.play('sound-pack', 1, pack);
	await sounds.play('first', 2, first);
	await sounds.play('second', 3, second);
	sounds.stop('first');

	expect([pack.paused, first.paused, second.paused]).toEqual([false, true, false]);
});

test('the oldest of nine sounds makes room', async () => {
	const sounds = new PhoneSounds();
	const played = Array.from({ length: 9 }, audio);

	for (const [index, sound] of played.entries()) {
		await sounds.play('first', index, sound);
	}

	expect(played.map((sound) => sound.paused)).toEqual([true, ...Array(8).fill(false)]);
});

test('a stop leaves the texts of other addons waiting', () => {
	const sounds = new PhoneSounds();

	sounds.speak('first', 1, 'one');
	sounds.speak('second', 2, 'two');
	sounds.speak('first', 3, 'three');
	sounds.stop('second');
	expect(spoken).toEqual(['one']);

	current?.dispatchEvent(new Event('end'));
	expect(spoken).toEqual(['one', 'three']);

	sounds.speak('second', 4, 'four');
	sounds.stop('first');
	expect(spoken).toEqual(['one', 'three', 'four']);
});
