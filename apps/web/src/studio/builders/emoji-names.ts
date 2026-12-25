import type { EmojiEntry } from '~/studio/discord-data/emoji';

/** Finds the emoji a picture is named after, as the codepoints Discord asks a pack for. */
export type EmojiMatcher = (fileName: string) => string | undefined;

const DRAWN_IN_COLOUR = 'fe0f';
const TONES = ['1f3fb', '1f3fc', '1f3fd', '1f3fe', '1f3ff'];
const FIRST_FLAG_LETTER = 0x1f1e6;
const FIRST_TAG_LETTER = 0xe0061;
const BLACK_FLAG = '1f3f4';
const LAST_TAG = 'e007f';
const SHORTEST_UNKNOWN = 4;
const EXTENSION = /\.(?:png|webp|gif|jpe?g|svg)$/i;
const COPY_OR_SCALE = /(?:@\dx|\s*\(\d+\)|\s+copy(?:\s+\d+)?)$/i;
const CODEPOINTS = /^[0-9a-f]{1,6}(?:[-_\s][0-9a-f]{1,6})*$/;
const PREFIX = /^(?:emoji_?)?u\+?(?=[0-9a-f]{2})/;
const STYLE = /_(?:3d|color|flat|high_contrast|default)$/;
const TONE_NAME = /_tone([1-5])$/;
const COUNTRY = /^[A-Z]{2}$/;
const REGION = /^([A-Z]{2})-([A-Z]{3})$/;

function letters(text: string, first: number): string[] {
	return [...text.toLowerCase()].map((letter) =>
		(first + letter.charCodeAt(0) - 'a'.charCodeAt(0)).toString(16),
	);
}

function flagOf(name: string): string | undefined {
	const region = REGION.exec(name);

	if (region) {
		return [BLACK_FLAG, ...letters(region.slice(1).join(''), FIRST_TAG_LETTER), LAST_TAG].join(
			'-',
		);
	}

	return COUNTRY.test(name) ? letters(name, FIRST_FLAG_LETTER).join('-') : undefined;
}

/**
 * An emoji's codepoints as a pack names its picture.
 * @param emoji The emoji.
 * @returns Lowercase hex, joined with dashes.
 */
export function codepointsOf(emoji: string): string {
	return [...emoji].map((character) => character.codePointAt(0)!.toString(16)).join('-');
}

function pointsIn(name: string): string[] | undefined {
	const bare = name.replace(PREFIX, '');

	return CODEPOINTS.test(bare)
		? bare.split(/[-_\s]/).map((point) => point.replace(/^0+(?=.)/, ''))
		: undefined;
}

function keyOf(points: string[]): string {
	return points.filter((point) => point !== DRAWN_IN_COLOUR).join('-');
}

function withTones(emoji: string, points: string[]): string {
	const plain = emoji.split('-');
	const result: string[] = [];
	let place = 0;

	for (const point of points.filter((entry) => entry !== DRAWN_IN_COLOUR)) {
		if (TONES.includes(point)) {
			place += plain[place] === DRAWN_IN_COLOUR ? 1 : 0;
			result.push(point);
		} else {
			while (plain[place] === DRAWN_IN_COLOUR) {
				result.push(plain[place]);
				place += 1;
			}

			result.push(point);
			place += 1;
		}
	}

	return [...result, ...plain.slice(place)].join('-');
}

function plainName(name: string): string {
	return name
		.toLowerCase()
		.replaceAll(':', '')
		.replace(/[\s-]+/g, '_');
}

/**
 * Reads what emoji a picture is of from its name, whichever set it comes from: its codepoints as Noto, OpenMoji,
 * Twemoji and Fluent write them, Discord's name for it, or a flag's country.
 * @param entries Discord's emoji.
 * @returns The matcher; it answers nothing for a name it can't place.
 */
export function emojiMatcher(entries: EmojiEntry[]): EmojiMatcher {
	const byPoints = new Map<string, string>();
	const byName = new Map<string, string>();

	for (const { surrogates, names } of entries) {
		const codepoints = codepointsOf(surrogates);

		byPoints.set(keyOf(codepoints.split('-')), codepoints);

		for (const name of names) {
			byName.set(plainName(name), codepoints);
		}
	}

	function known(points: string[]): string | undefined {
		const key = keyOf(points);
		const plain = byPoints.get(key);

		if (plain || !points.some((point) => TONES.includes(point))) {
			return plain;
		}

		const untoned = byPoints.get(keyOf(points.filter((point) => !TONES.includes(point))));

		return untoned && withTones(untoned, points);
	}

	function named(name: string): string | undefined {
		const tone = TONE_NAME.exec(name);
		const emoji = byName.get(tone ? name.slice(0, tone.index) : name);

		if (!emoji || !tone) {
			return emoji;
		}

		const [first, ...rest] = emoji.split('-');

		return withTones(emoji, [first, TONES[Number(tone[1]) - 1], ...rest]);
	}

	return (fileName) => {
		const base = fileName.split(/[\\/]/).at(-1) ?? '';
		const bare = base.replace(EXTENSION, '').replace(COPY_OR_SCALE, '');
		const flag = flagOf(bare);
		const name = plainName(bare);
		const points = pointsIn(bare.toLowerCase());
		const last = pointsIn(name.split('_').at(-1) ?? '');
		const other = points?.every((point) => point.length >= SHORTEST_UNKNOWN)
			? points.join('-')
			: undefined;

		return (
			(flag && byPoints.get(flag)) ??
			(points && known(points)) ??
			named(name) ??
			named(name.replace(STYLE, '')) ??
			(last && known(last)) ??
			other
		);
	};
}
