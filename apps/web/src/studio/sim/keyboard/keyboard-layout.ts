import type { PhonePlatform } from '~/studio/session';

export type KeyboardLayer = 'letters' | 'numbers' | 'emoji';

export type KeyKind = 'char' | 'shift' | 'delete' | 'space' | 'return' | 'layer';

export type Key = { kind: KeyKind; label: string; value: string; width: number };

export type Edited = { value: string; caret: number };

export type Suggestion = { label: string; word: string; best: boolean };

const SUGGESTION_BAR = 44;
const KEYBOARD_HEIGHTS: Record<PhonePlatform, number> = { ios: 336, android: 316 };

const WORDS = [
	'the',
	'to',
	'and',
	'you',
	'that',
	'it',
	'is',
	'for',
	'this',
	'with',
	'what',
	'have',
	'just',
	'but',
	'not',
	'are',
	'was',
	'can',
	'like',
	'know',
	'do',
	'so',
	'if',
	'they',
	'get',
	'how',
	'about',
	'when',
	'think',
	'there',
	'would',
	'one',
	'good',
	'all',
	'yeah',
	'thanks',
	'thank',
	'time',
	'going',
	'want',
	'really',
	'right',
	'now',
	'here',
	'people',
	'server',
	'channel',
	'message',
	'discord',
	'plugin',
	'please',
	'maybe',
	'sure',
	'today',
	'tomorrow',
	'tonight',
	'though',
	'through',
	'thought',
	'which',
	'where',
	'why',
	'who',
	'will',
	'work',
	'working',
	'works',
	'well',
	'were',
	"what's",
	'with',
	'without',
	'hello',
	'hey',
	'help',
	'have',
	'having',
	'got',
	'great',
	'game',
	'gonna',
	'later',
	'last',
	'let',
	'lol',
	'look',
	'love',
	'make',
	'more',
	'much',
	'need',
	'new',
	'nice',
	'night',
	'okay',
	'only',
	'other',
	'over',
	'play',
	'probably',
	'said',
	'same',
	'see',
	'send',
	'should',
	'some',
	'something',
	'still',
	'stuff',
	'test',
	'testing',
	'than',
	'then',
	'them',
	'these',
	'thing',
	'things',
	'try',
	'update',
	'very',
	'wait',
	'way',
	'week',
	'weekend',
	'your',
	"you're",
	'awesome',
	'actually',
	'again',
];

const CORRECTIONS: Record<string, string> = {
	teh: 'the',
	dont: "don't",
	cant: "can't",
	wont: "won't",
	im: "I'm",
	ive: "I've",
	i: 'I',
	youre: "you're",
	thats: "that's",
	whats: "what's",
	doesnt: "doesn't",
	didnt: "didn't",
	isnt: "isn't",
	recieve: 'receive',
	definately: 'definitely',
	seperate: 'separate',
	untill: 'until',
	wierd: 'weird',
	thier: 'their',
};

export const EMOJI = [
	'😂',
	'❤️',
	'🤣',
	'👍',
	'😭',
	'🙏',
	'😘',
	'🥰',
	'😍',
	'😊',
	'🎉',
	'😁',
	'💕',
	'🥺',
	'😅',
	'🔥',
	'☺️',
	'🤦',
	'♥️',
	'🤷',
	'🙄',
	'😆',
	'🤗',
	'😉',
	'🎂',
	'🤔',
	'👏',
	'🙂',
	'😳',
	'🥳',
	'😎',
	'👌',
	'💜',
	'😔',
	'💪',
	'✨',
	'💖',
	'👀',
	'😋',
	'😏',
	'😢',
	'👉',
	'💗',
	'😩',
	'💯',
	'🌹',
	'💞',
	'🎈',
];

const IOS_LETTERS = ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'];
const IOS_NUMBERS = ['1234567890', '-/:;()$&@"', ".,?!'"];
const ANDROID_NUMBERS = ['1234567890', '@#$_&-+()/', '*"\':;!?'];

const char = (value: string): Key => ({ kind: 'char', label: value, value, width: 1 });
const special = (kind: KeyKind, label: string, width: number, value = ''): Key => ({
	kind,
	label,
	value,
	width,
});

function middleRows(rows: string[], layer: KeyboardLayer): Key[][] {
	const [first, second, third] = rows.map((row) => [...row].map(char));
	const shiftKey =
		layer === 'letters' ? special('shift', '⇧', 1.4) : special('layer', '#+=', 1.4, 'letters');

	return [first, second, [shiftKey, ...third, special('delete', '⌫', 1.4)]];
}

function bottomRow(platform: PhonePlatform, layer: KeyboardLayer): Key[] {
	const switcher =
		layer === 'letters'
			? special('layer', platform === 'ios' ? '123' : '?123', 1.4, 'numbers')
			: special('layer', 'ABC', 1.4, 'letters');
	const emoji = special('layer', '☺', 1.2, 'emoji');
	const returnKey = special('return', platform === 'ios' ? 'return' : '↵', 2);

	return platform === 'ios'
		? [switcher, emoji, special('space', 'space', 5), returnKey]
		: [switcher, char(','), emoji, special('space', '', 4), char('.'), returnKey];
}

/**
 * The keys of a keyboard layer, row by row, laid out as the platform's own keyboard.
 * @param platform iOS or Android.
 * @param layer Letters, numbers or symbols.
 * @returns The rows of keys.
 */
export function keyRows(platform: PhonePlatform, layer: KeyboardLayer): Key[][] {
	if (layer === 'emoji') {
		return [
			[
				special('layer', 'ABC', 1.4, 'letters'),
				special('space', 'space', 5),
				special('delete', '⌫', 1.4),
			],
		];
	}

	const rows =
		layer === 'letters' ? IOS_LETTERS : platform === 'ios' ? IOS_NUMBERS : ANDROID_NUMBERS;

	return [...middleRows(rows, layer), bottomRow(platform, layer)];
}

/**
 * The keyboard's height in points, home indicator or navigation bar included, as the composer's inset sees it.
 * @param platform iOS or Android.
 * @returns The height.
 */
export function keyboardHeight(platform: PhonePlatform): number {
	return KEYBOARD_HEIGHTS[platform];
}

/** @returns The suggestion bar's height in points. */
export function suggestionBarHeight(): number {
	return SUGGESTION_BAR;
}

/**
 * Replaces the selection with text, as a key press does.
 * @param value The field's text.
 * @param start Where the selection starts.
 * @param end Where it ends.
 * @param text What the key types.
 * @returns The new text and caret.
 */
export function typeText(value: string, start: number, end: number, text: string): Edited {
	return { value: value.slice(0, start) + text + value.slice(end), caret: start + text.length };
}

/**
 * Deletes the selection, or the character before the caret, keeping emoji whole.
 * @param value The field's text.
 * @param start Where the selection starts.
 * @param end Where it ends.
 * @returns The new text and caret.
 */
export function deleteBack(value: string, start: number, end: number): Edited {
	if (start !== end) {
		return { value: value.slice(0, start) + value.slice(end), caret: start };
	}

	const before = [...new Intl.Segmenter().segment(value.slice(0, start))].map(
		({ segment }) => segment,
	);
	const kept = before.slice(0, -1).join('');

	return { value: kept + value.slice(start), caret: kept.length };
}

/**
 * The word being typed just before the caret.
 * @param before The text before the caret.
 * @returns The word, or an empty string.
 */
export function wordBefore(before: string): string {
	return /[\p{L}']+$/u.exec(before)?.[0] ?? '';
}

function matchCase(word: string, typed: string): string {
	return typed[0] && typed[0] === typed[0].toUpperCase()
		? word[0].toUpperCase() + word.slice(1)
		: word;
}

/**
 * What autocorrect turns a finished word into, if anything.
 * @param word The word just typed.
 * @returns The corrected word, or undefined to keep it.
 */
export function corrected(word: string): string | undefined {
	const fix = CORRECTIONS[word.toLowerCase()];

	return fix && fix !== word ? matchCase(fix, word) : undefined;
}

/**
 * Three suggestions for the word before the caret: the word as typed, the best guess, and another.
 * @param before The text before the caret.
 * @returns The suggestions, best marked.
 */
export function suggestions(before: string): Suggestion[] {
	const typed = wordBefore(before);

	if (!typed) {
		const starters =
			before.trim() === '' || /[.!?]\s*$/.test(before)
				? ['I', 'The', "I'm"]
				: ['I', 'the', 'and'];

		return starters.map((word, index) => ({ label: word, word, best: index === 1 }));
	}

	const lower = typed.toLowerCase();
	const fix = corrected(typed);
	const completions = WORDS.filter((word) => word.startsWith(lower) && word !== lower).map(
		(word) => matchCase(word, typed),
	);
	const guesses = [
		...new Set([fix, ...completions].filter((word): word is string => Boolean(word))),
	];

	return [
		{ label: `“${typed}”`, word: typed, best: guesses.length === 0 },
		...guesses.slice(0, 2).map((word, index) => ({ label: word, word, best: index === 0 })),
	];
}

/**
 * Replaces the word before the caret with a picked suggestion and a space.
 * @param value The field's text.
 * @param caret Where the caret is.
 * @param word The picked word.
 * @returns The new text and caret.
 */
export function pickSuggestion(value: string, caret: number, word: string): Edited {
	const start = caret - wordBefore(value.slice(0, caret)).length;

	return typeText(value, start, caret, `${word} `);
}

/**
 * Corrects the word before the caret as a space or punctuation finishes it.
 * @param value The field's text.
 * @param caret Where the caret is.
 * @returns The new text and caret, unchanged when nothing needs correcting.
 */
export function autocorrect(value: string, caret: number): Edited {
	const word = wordBefore(value.slice(0, caret));
	const fix = word ? corrected(word) : undefined;

	return fix ? typeText(value, caret - word.length, caret, fix) : { value, caret };
}

/**
 * Whether the next letter starts a sentence, so the keyboard shifts on its own.
 * @param before The text before the caret.
 * @returns True at the start or after a sentence ends.
 */
export function startsSentence(before: string): boolean {
	return before.trim() === '' || /[.!?]\s+$/.test(before);
}
