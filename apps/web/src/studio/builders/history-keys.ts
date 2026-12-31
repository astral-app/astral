import { historyKey } from '~/studio/keys';

const FIELDS = 'input, textarea, select, [contenteditable]';
const BUILDER_FIELDS = '.builder, .toml-source, .color-popover';

function keepsItsOwnUndo(target: EventTarget | null): boolean {
	return (
		target instanceof Element &&
		target.matches(FIELDS) &&
		(target.matches('[data-own-undo]') || !target.closest(BUILDER_FIELDS))
	);
}

/**
 * Listens for the undo and redo keys while a builder is open. Fields that aren't part of the addon, such as a
 * search box, keep the browser's own undo.
 * @param step Undoes or redoes.
 * @returns Stops listening.
 */
export function listenForHistoryKeys(step: (wanted: 'undo' | 'redo') => void): () => void {
	function keydown(event: KeyboardEvent) {
		const wanted = historyKey(event);

		if (
			!wanted ||
			event.defaultPrevented ||
			keepsItsOwnUndo(event.target) ||
			document.querySelector('[role=dialog][aria-modal=true]')
		) {
			return;
		}

		event.preventDefault();
		step(wanted);
	}

	addEventListener('keydown', keydown);

	return () => removeEventListener('keydown', keydown);
}
