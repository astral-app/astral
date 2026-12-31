import { hoverTooltip } from '@codemirror/view';

import { patternAt, type PatternExamples } from './language-server';

type Post = (text: string) => void;

function readable(text: string): string {
	return /^\s|\s$|[^\P{C}\u200d]/u.test(text) ? JSON.stringify(text) : text;
}

function examplesRow(title: string, texts: string[], post: Post | undefined): HTMLElement[] {
	if (texts.length === 0) {
		return [];
	}

	const row = document.createElement('div');
	const label = document.createElement('span');

	row.className = 'pg-examples';
	label.textContent = title;
	row.append(label);

	for (const text of texts) {
		const isSendable = text.trim() === text;
		const example = document.createElement(post && isSendable ? 'button' : 'code');

		example.textContent = readable(text);

		if (post && isSendable) {
			example.title = 'Post it on the phone';
			example.addEventListener('click', () => post(text));
		}

		row.append(example);
	}

	return [row];
}

function described(found: PatternExamples, post: Post | undefined): HTMLElement {
	const box = document.createElement('div');

	box.className = 'pg-doc';
	box.append(
		...examplesRow('Catches', found.catches, post),
		...examplesRow('Just misses', found.misses, post),
	);

	if (found.note) {
		const note = document.createElement('p');

		note.textContent = found.note;
		box.append(note);
	}

	return box;
}

/**
 * Shows texts that a search pattern catches, and texts that miss it by one character, when it is pointed at.
 * @param post Posts a text on the simulated phone, if there is one.
 * @returns The extension.
 */
export function patternHover(post: () => Post | undefined) {
	return hoverTooltip((view, position) => {
		const found = patternAt(view, position);

		return found
			? {
					pos: found.from,
					end: found.to,
					above: true,
					create: () => ({ dom: described(found, post()) }),
				}
			: null;
	});
}
