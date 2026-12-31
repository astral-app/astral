import type * as rust from './engine/rust/phone-came-from.gen';

import { pathOf } from './workspace/plugin-files';

/** A word on the screen, or a word of a text an earlier answer named. */
export type WordQuestion = rust.Question;
/** The way back from a word to where it entered the addon. */
export type Trail = rust.Trail;
export type TrailLink = rust.Link;
export type TrailSource = rust.Source;

/** A place the studio can show: a line of a file, or a moment in History. */
export type StudioPlace = { line: number; path: string } | { moment: number };

/** A word of a text, and the text in front of it. */
export type ShownWord = { before: string; word: string };

const STUDIO = 'studio.';
const WORD = /[\p{L}\p{M}\p{N}_]+/gu;

function fieldText(field: string | null): string {
	return field ? `, field ${field}` : '';
}

/**
 * Lists the words of a text.
 * @param text The text.
 * @returns The words in order.
 */
export function wordsOf(text: string): ShownWord[] {
	return [...text.matchAll(WORD)].map((match) => ({
		before: text.slice(0, match.index),
		word: match[0],
	}));
}

/**
 * Finds the word around a place in a text.
 * @param text The text.
 * @param offset The place, counted in characters.
 * @returns The word, or undefined between words.
 */
export function wordAround(text: string, offset: number): ShownWord | undefined {
	return wordsOf(text).find(
		({ before, word }) => before.length <= offset && offset <= before.length + word.length,
	);
}

/**
 * Says where a word came from.
 * @param source Where the trail ends.
 * @returns The place in plain words.
 */
export function sourceText(source: TrailSource): string {
	switch (source.source) {
		case 'event':
			return `${source.name} event${fieldText(source.field)}`;
		case 'setting':
			return `Setting ${source.key}`;
		case 'storage':
			return `Storage ${source.key}`;
		case 'file':
			return `File ${source.name}`;
		case 'web':
			return `Answer from ${source.address}${fieldText(source.field)}`;
		case 'handed':
			return `Given to your code by ${source.to}${fieldText(source.field)}`;
		case 'answer':
			return `${source.call === '?' ? 'A call to astral' : source.call} answered it${fieldText(source.field)}`;
		case 'number':
			return 'A number. Numbers are not followed further back';
		case 'bytes':
			return 'Built from single bytes, so where it came from is lost';
		case 'code':
			return 'Written in the code';
		case 'discord':
			return 'Discord wrote it, and no addon touched it';
		case 'forgotten':
			return 'Too long ago. The studio no longer keeps the steps before this';
	}
}

/**
 * Says what one step of a trail did.
 * @param link The step.
 * @returns The step in plain words.
 */
export function linkText(link: TrailLink): string {
	switch (link.kind) {
		case 'shown':
			return `Shown by ${link.addon.startsWith(STUDIO) ? 'your addon' : link.addon} with ${link.way}`;
		case 'joined':
			return 'Joined with other text';
		case 'called':
			return link.name === '?'
				? `Read${fieldText(link.field)}`
				: `Went through ${link.name}${fieldText(link.field)}`;
		case 'kept':
			return `Kept in ${sourceText(link.place).toLowerCase()} and read again`;
	}
}

/**
 * Says why a step may not be the way the word went.
 * @param link The step.
 * @returns The reason, or undefined for a step that is certain.
 */
export function doubtText(link: TrailLink): string | undefined {
	if (link.sure) {
		return undefined;
	}

	return link.beside.length > 0
		? 'The word could also have come from another text below.'
		: 'This step changed the word, so the text before it does not contain it.';
}

/**
 * Finds the moment in History a source belongs to.
 * @param source Where the trail ends.
 * @returns The moment, or undefined when the source has none.
 */
export function momentOf(source: TrailSource): { moment: number } | undefined {
	return 'moment' in source && source.moment !== null ? { moment: source.moment } : undefined;
}

/**
 * Finds the line in the editor that a step happened on.
 * @param plugin The id of the addon in the editor.
 * @param line The line as the phone names it.
 * @returns The file and line, or undefined for another addon's code.
 */
export function editorPlace(
	plugin: string,
	line: rust.Line | null,
): { line: number; path: string } | undefined {
	const path = line && pathOf(plugin, line.chunk);

	return line && path ? { line: line.line, path } : undefined;
}
