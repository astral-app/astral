import { StateEffect, StateField, type EditorState, type Extension } from '@codemirror/state';
import {
	Decoration,
	EditorView,
	WidgetType,
	showTooltip,
	type DecorationSet,
	type Tooltip,
} from '@codemirror/view';

import type { EarlierRun, LiveLine, LiveValue, Unran } from '~/studio/debugging/live-values';

type ReadEarlier = (line: number) => Promise<EarlierRun[]>;

/** Puts the last values beside the lines that ran. */
export const setLiveValues = StateEffect.define<ReadonlyMap<number, LiveLine>>();

/** Shades the lines that have not run. */
export const setUnran = StateEffect.define<Unran>();

const setEarlier = StateEffect.define<Tooltip | null>();

/**
 * Writes values as they stand beside a line.
 * @param values The values.
 * @returns The text, such as `total = 7, scale = 2`.
 */
export function valuesText(values: LiveValue[]): string {
	return values.map(({ name, value }) => `${name} = ${value}`).join(', ');
}

class ValuesWidget extends WidgetType {
	constructor(readonly line: LiveLine) {
		super();
	}

	override eq(other: ValuesWidget) {
		return (
			other.line.runs === this.line.runs &&
			valuesText(other.line.values) === valuesText(this.line.values)
		);
	}

	override toDOM() {
		const button = document.createElement('button');
		const count = document.createElement('span');

		button.type = 'button';
		button.className = 'pg-live-values';
		button.title = 'Show earlier values';
		count.className = 'pg-live-count';
		count.textContent = `ran ${this.line.runs}×`;
		button.append(valuesText(this.line.values), count);

		return button;
	}

	override ignoreEvent() {
		return false;
	}
}

class MissingWidget extends WidgetType {
	constructor(
		readonly missing: number,
		readonly all: number,
	) {
		super();
	}

	override eq(other: MissingWidget) {
		return other.missing === this.missing && other.all === this.all;
	}

	override toDOM() {
		const note = document.createElement('span');

		note.className = 'pg-unran-count';
		note.textContent =
			this.missing === this.all
				? 'never ran'
				: `${this.missing} of ${this.all} lines never ran`;

		return note;
	}
}

const UNRAN_LINE = Decoration.line({ class: 'pg-unran-line' });

function shaded(state: EditorState, unran: Unran): DecorationSet {
	const { doc } = state;
	const lines = unran.lines
		.filter((line) => line <= doc.lines)
		.map((line) => UNRAN_LINE.range(doc.line(line).from));
	const counts = unran.functions
		.filter(({ line }) => line <= doc.lines)
		.map(({ line, missing, all }) =>
			Decoration.widget({ widget: new MissingWidget(missing, all), side: 2 }).range(
				doc.line(line).to,
			),
		);

	return Decoration.set([...lines, ...counts], true);
}

const unranField = StateField.define<DecorationSet>({
	create: () => Decoration.none,
	update(shown, transaction) {
		for (const effect of transaction.effects) {
			if (effect.is(setUnran)) {
				return shaded(transaction.state, effect.value);
			}
		}

		return transaction.docChanged ? shown.map(transaction.changes) : shown;
	},
	provide: (field) => EditorView.decorations.from(field),
});

function decorated(state: EditorState, lines: ReadonlyMap<number, LiveLine>): DecorationSet {
	return Decoration.set(
		[...lines]
			.filter(([number, line]) => line.values.length > 0 && number <= state.doc.lines)
			.map(([number, line]) =>
				Decoration.widget({ widget: new ValuesWidget(line), side: 1 }).range(
					state.doc.line(number).to,
				),
			),
		true,
	);
}

const valuesField = StateField.define<DecorationSet>({
	create: () => Decoration.none,
	update(shown, transaction) {
		for (const effect of transaction.effects) {
			if (effect.is(setLiveValues)) {
				return decorated(transaction.state, effect.value);
			}
		}

		return transaction.docChanged ? shown.map(transaction.changes) : shown;
	},
	provide: (field) => EditorView.decorations.from(field),
});

const earlierField = StateField.define<Tooltip | null>({
	create: () => null,
	update(tooltip, transaction) {
		for (const effect of transaction.effects) {
			if (effect.is(setEarlier)) {
				return effect.value;
			}
		}

		return transaction.docChanged || transaction.selection ? null : tooltip;
	},
	provide: (field) => showTooltip.from(field),
});

function earlierList(runs: EarlierRun[]): HTMLElement {
	const list = document.createElement('div');

	list.className = 'pg-doc pg-live-earlier';

	for (const { run, values } of runs) {
		const row = document.createElement('code');

		row.textContent = `run ${run}: ${valuesText(values)}`;
		list.append(row);
	}

	if (runs.length === 0) {
		list.textContent = 'It had no other values in earlier runs.';
	}

	return list;
}

async function showEarlier(view: EditorView, position: number, read: ReadEarlier) {
	const line = view.state.doc.lineAt(position);
	const runs = await read(line.number).catch(() => []);

	if (line.to <= view.state.doc.length) {
		view.dispatch({
			effects: setEarlier.of({
				pos: line.to,
				above: false,
				create: () => ({ dom: earlierList(runs) }),
			}),
		});
	}
}

/**
 * Shows the last values at the end of each line, and earlier ones on a click.
 * @param read Reads a line's earlier values.
 * @returns The editor extension.
 */
export function liveValues(read: ReadEarlier): Extension {
	return [
		valuesField,
		unranField,
		earlierField,
		EditorView.domEventHandlers({
			mousedown(event, view) {
				const target = event.target instanceof Element ? event.target : null;
				const button = target?.closest('.pg-live-values');

				if (!button) {
					return false;
				}

				event.preventDefault();
				void showEarlier(view, view.posAtDOM(button), read);

				return true;
			},
			keydown(event, view) {
				if (event.key === 'Escape' && view.state.field(earlierField)) {
					view.dispatch({ effects: setEarlier.of(null) });

					return true;
				}

				return false;
			},
		}),
	];
}
