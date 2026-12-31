const reader = new Intl.Segmenter(undefined, { granularity: 'word' });

/**
 * Splits text of a script that puts no spaces between words, such as Thai or Khmer, with the browser's own word list.
 * @param text The text.
 * @returns Its words in order; joined they are the text again.
 */
export function wordsIn(text: string): string[] {
	return Array.from(reader.segment(text), ({ segment }) => segment);
}
