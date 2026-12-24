import { type Extension, StateEffect, StateField } from '@codemirror/state';
import { type EditorView, type Panel, keymap, showPanel } from '@codemirror/view';

import { callsAt, revealRange, symbolsNamed, type Found } from './language-server';

type Shown = { title: string; search?: boolean; groups: (query: string) => Group[] };
type Group = { label?: string; items: Found[] };

const showNavigation = StateEffect.define<Shown | null>();

function close(view: EditorView): boolean {
	if (!view.state.field(navigationField, false)) {
		return false;
	}

	view.dispatch({ effects: showNavigation.of(null) });
	view.focus();

	return true;
}

function choice(view: EditorView, item: Found): HTMLElement {
	const row = document.createElement('li');
	const button = document.createElement('button');
	const detail = document.createElement('span');

	button.type = 'button';
	button.textContent = item.name;
	detail.textContent = `${item.detail}line ${item.range.start.line + 1}`;
	button.append(detail);
	button.addEventListener('click', () => {
		close(view);
		revealRange(view, item.range);
	});
	row.append(button);

	return row;
}

function groupOf(view: EditorView, group: Group): HTMLElement[] {
	const list = document.createElement('ul');

	list.append(...group.items.map((item) => choice(view, item)));

	if (!group.label) {
		return [list];
	}

	const label = document.createElement('h4');

	label.textContent = group.items.length > 0 ? group.label : `${group.label}: none`;

	return [label, list];
}

function panel(view: EditorView, shown: Shown): Panel {
	const dom = document.createElement('section');
	const results = document.createElement('div');
	const render = (query: string) =>
		results.replaceChildren(...shown.groups(query).flatMap((group) => groupOf(view, group)));

	dom.className = 'pg-navigation';
	dom.ariaLabel = shown.title;

	if (shown.search) {
		const input = document.createElement('input');

		input.type = 'search';
		input.placeholder = shown.title;
		input.ariaLabel = shown.title;
		input.addEventListener('input', () => render(input.value));
		dom.append(input);
	}

	dom.append(results);
	dom.addEventListener('keydown', (event) => {
		if (event.key === 'Escape') {
			event.preventDefault();
			close(view);
		} else if (event.key === 'Enter' && event.target instanceof HTMLInputElement) {
			event.preventDefault();
			results.querySelector('button')?.click();
		}
	});
	render('');

	return {
		dom,
		top: true,
		mount: () => dom.querySelector<HTMLElement>('input, button')?.focus(),
	};
}

const navigationField = StateField.define<Shown | null>({
	create: () => null,
	update(shown, transaction) {
		const changed = transaction.effects.find((effect) => effect.is(showNavigation));

		return changed ? changed.value : transaction.docChanged ? null : shown;
	},
	provide: (field) =>
		showPanel.from(field, (shown) => (shown ? (view) => panel(view, shown) : null)),
});

/**
 * Lists the functions, classes and locals of the open file to go to one by part of its name.
 * @param view The editor.
 * @returns Whether the list opened.
 */
export function goToSymbol(view: EditorView): boolean {
	const groups = (query: string) => [{ items: symbolsNamed(view, query) }];

	view.dispatch({ effects: showNavigation.of({ title: 'Go to symbol', search: true, groups }) });

	return true;
}

/**
 * Lists the functions that call the one at the cursor, and those it calls.
 * @param view The editor.
 * @returns Whether there is a function at the cursor.
 */
export function showCalls(view: EditorView): boolean {
	const found = callsAt(view);

	if (!found) {
		return false;
	}

	const groups = () => [
		{ label: `Calls to ${found.name}`, items: found.incoming },
		{ label: `Calls from ${found.name}`, items: found.outgoing },
	];

	view.dispatch({ effects: showNavigation.of({ title: `Calls of ${found.name}`, groups }) });

	return true;
}

/**
 * Go to symbol (Mod-Shift-O) and the calls of the function at the cursor (Alt-F12).
 * @returns The editor extensions.
 */
export function navigationPanel(): Extension[] {
	return [
		navigationField,
		keymap.of([
			{ key: 'Mod-Shift-o', run: goToSymbol },
			{ key: 'Alt-F12', run: showCalls },
			{ key: 'Escape', run: close },
		]),
	];
}
