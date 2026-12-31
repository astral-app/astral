import type { Completion, CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import { Facet } from '@codemirror/state';

import { isPicture } from '~/studio/workspace/plugin-media';

const TYPED = /["'`]([\w./-]*)$/;

/** The paths of the open plugin's pictures and sounds, read when they are asked for. */
export const mediaPaths = Facet.define<() => string[], () => string[]>({
	combine: ([read]) => read ?? (() => []),
});

function isInString(before: string): boolean {
	let open = '';

	for (let index = 0; index < before.length; index += 1) {
		const letter = before[index];

		if (letter === '\\') {
			index += 1;
		} else if (open) {
			open = letter === open ? '' : open;
		} else if (`"'\``.includes(letter)) {
			open = letter;
		}
	}

	return open !== '';
}

function option(path: string): Completion {
	return { label: path, type: 'text', detail: isPicture(path) ? 'picture' : 'sound' };
}

/**
 * Suggests the plugin's pictures and sounds inside a string.
 * @param context Where the suggestions were asked for.
 * @returns The paths, or nothing outside a string or when none fits what is typed.
 */
export function mediaCompletions({ state, pos }: CompletionContext): CompletionResult | null {
	const line = state.doc.lineAt(pos);
	const before = line.text.slice(0, pos - line.from);
	const typed = TYPED.exec(before)?.[1];

	if (typed === undefined || !isInString(before)) {
		return null;
	}

	const paths = state
		.facet(mediaPaths)()
		.filter((path) => path.toLowerCase().includes(typed.toLowerCase()));

	return paths.length > 0
		? { from: pos - typed.length, options: paths.map(option), validFor: /^[\w./-]*$/ }
		: null;
}
