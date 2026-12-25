import { drawnAsPng, moves } from './drawing';
import type { DroppedFile } from './dropped-files';
import type { EmojiMatcher } from './emoji-names';
import type { EmojiPack } from './emoji-pack';
import { packedFile } from './icon-pack';

type Picture = DroppedFile & { type: string };
type Pictures = Pick<EmojiPack, 'emoji' | 'animated'>;

/** What came of a dropped set. */
export type EmojiSet = Pictures & {
	/** The files whose names matched no emoji. */
	unmatched: string[];
	/** The files that matched one but couldn't be read as pictures. */
	broken: string[];
};
export type EmojiSetOptions = {
	match: EmojiMatcher;
	/** Hears how many emoji are done, of how many. */
	progress?: (done: number, all: number) => void;
	draw?: typeof drawnAsPng;
};

const TYPES: Record<string, string> = {
	png: 'image/png',
	webp: 'image/webp',
	gif: 'image/gif',
	jpg: 'image/jpeg',
	jpeg: 'image/jpeg',
	svg: 'image/svg+xml',
};
const HIDDEN = /(?:^|\/)(?:__MACOSX\/|\.)/;
const COLOURLESS = /(?:^|\/)[^/]*(?:black|mono|outline|high.contrast)[^/]*\//i;
const FOLDER_SIZE = /(?:^|\/)[^/]*?(\d{2,4})(?:x\d+)?(?:px)?\/[^/]*$/;
const SHARP = 128;
const PNG_START = [0x89, 0x50, 0x4e, 0x47];
const AT_ONCE = 8;
const RANK = { colourless: 0, small: 1, drawing: 2, unknown: 3, sharp: 4 };

function typeOf(path: string): string | undefined {
	return TYPES[path.slice(path.lastIndexOf('.') + 1).toLowerCase()];
}

function rankOf({ path, type }: Picture): number {
	const size = Number(FOLDER_SIZE.exec(path)?.[1] ?? 0);

	if (COLOURLESS.test(path)) {
		return RANK.colourless;
	}

	if (type === TYPES.svg) {
		return RANK.drawing;
	}

	if (size === 0) {
		return RANK.unknown;
	}

	return size < SHARP ? RANK.small + size / SHARP / 2 : RANK.sharp + SHARP / size / 2;
}

function isMoving(type: string): boolean {
	return type === TYPES.webp || type === TYPES.gif;
}

function better(candidate: Picture, known: Picture | undefined): Picture {
	return known && rankOf(known) >= rankOf(candidate) ? known : candidate;
}

/**
 * Finds the emoji in a set of pictures, the best picture of each when the set has several, and draws those the
 * phone can't show as they are.
 * @param files The set's files.
 * @param options How names match, and who hears the progress.
 * @returns The emoji by their codepoints, and what was left out.
 */
export async function emojiSetIn(
	files: DroppedFile[],
	{ match, progress, draw = drawnAsPng }: EmojiSetOptions,
): Promise<EmojiSet> {
	const still = new Map<string, Picture>();
	const moving = new Map<string, Picture>();
	const set: EmojiSet = { emoji: {}, animated: {}, unmatched: [], broken: [] };

	for (const file of files) {
		const type = typeOf(file.path);

		if (!type || HIDDEN.test(file.path)) {
			continue;
		}

		const codepoints = match(file.path);

		if (!codepoints) {
			set.unmatched.push(file.path);
			continue;
		}

		const list = isMoving(type) ? moving : still;

		list.set(codepoints, better({ ...file, type }, list.get(codepoints)));
	}

	const found = [...new Set([...still.keys(), ...moving.keys()])];
	let done = 0;

	async function addMoving(codepoints: string, { type, read }: Picture) {
		const bytes = await read();

		if (moves(type, bytes)) {
			set.animated[codepoints] = packedFile(`x.${type.split('/')[1]}`, bytes);
		}

		if (!still.has(codepoints)) {
			set.emoji[codepoints] = packedFile('x.png', await draw(type, bytes));
		}
	}

	async function addStill(codepoints: string, { type, read }: Picture) {
		const bytes = await read();
		const png = PNG_START.every((byte, place) => bytes[place] === byte);

		set.emoji[codepoints] = packedFile('x.png', png ? bytes : await draw(type, bytes));
	}

	async function add(codepoints: string) {
		const steps = [
			[still.get(codepoints), addStill],
			[moving.get(codepoints), addMoving],
		] as const;

		for (const [picture, step] of steps) {
			try {
				await (picture && step(codepoints, picture));
			} catch {
				set.broken.push(picture?.path ?? codepoints);
			}
		}

		done += 1;
		progress?.(done, found.length);
	}

	for (let start = 0; start < found.length; start += AT_ONCE) {
		await Promise.all(found.slice(start, start + AT_ONCE).map(add));
	}

	return set;
}

/**
 * Says what came of a dropped set.
 * @param set The set.
 * @returns A sentence or more.
 */
export function setSummary({ emoji, animated, unmatched, broken }: EmojiSet): string {
	const count = new Set([...Object.keys(emoji), ...Object.keys(animated)]).size;
	const left = (paths: string[], reason: string) => {
		const names = paths.slice(0, 5).map((path) => path.split('/').at(-1));

		return paths.length === 0
			? ''
			: ` ${paths.length} ${paths.length === 1 ? 'picture' : 'pictures'} ${reason}: ${names.join(', ')}${paths.length > names.length ? '…' : ''}.`;
	};

	return `Added ${count} emoji.${left(unmatched, 'matched no emoji')}${left(broken, "couldn't be read")}`;
}
