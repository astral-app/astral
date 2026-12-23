import { cell } from './cell';

const STORAGE_KEY = 'astral.playground.layout';
const MIN_EDITOR = 320;
const MIN_DEVICE = 300;
const MIN_PANEL = 120;
const MIN_TOP = 240;
const DEFAULT_PANEL = 200;

type Stored = {
	editorWidth?: number;
	panelHeight?: number;
	panelHidden?: boolean;
	vim?: boolean;
	outline?: boolean;
	values?: boolean;
};

function readStored(): Stored {
	try {
		return (JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') as Stored | null) ?? {};
	} catch {
		return {};
	}
}

function clamp(value: number, low: number, high: number): number {
	return Math.max(low, Math.min(high, value));
}

/** The editor's width and the console's height, kept across visits. */
export class Layout {
	#editorWidth = cell<number | undefined>(undefined);
	#panelHeight = cell(DEFAULT_PANEL);
	#panelHidden = cell(true);
	#resizing = cell(false);
	#vim = cell(false);
	#outline = cell(false);
	#values = cell(false);

	constructor() {
		const stored = readStored();

		this.editorWidth = stored.editorWidth;
		this.panelHeight = stored.panelHeight ?? DEFAULT_PANEL;
		// The console starts folded to its tab bar: it's empty until a run reports something.
		this.panelHidden = stored.panelHidden ?? true;
		this.vim = stored.vim ?? false;
		this.outline = stored.outline ?? false;
		this.values = stored.values ?? false;
	}

	get editorWidth() {
		return this.#editorWidth.get();
	}
	set editorWidth(value: number | undefined) {
		this.#editorWidth.set(value);
	}
	get panelHeight() {
		return this.#panelHeight.get();
	}
	set panelHeight(value: number) {
		this.#panelHeight.set(value);
	}
	get panelHidden() {
		return this.#panelHidden.get();
	}
	set panelHidden(value: boolean) {
		this.#panelHidden.set(value);
	}
	get resizing() {
		return this.#resizing.get();
	}
	set resizing(value: boolean) {
		this.#resizing.set(value);
	}
	get vim() {
		return this.#vim.get();
	}
	set vim(value: boolean) {
		this.#vim.set(value);
	}
	get outline() {
		return this.#outline.get();
	}
	set outline(value: boolean) {
		this.#outline.set(value);
	}

	get values() {
		return this.#values.get();
	}
	set values(value: boolean) {
		this.#values.set(value);
	}

	save() {
		try {
			localStorage.setItem(
				STORAGE_KEY,
				JSON.stringify({
					editorWidth: this.editorWidth,
					panelHeight: this.panelHeight,
					panelHidden: this.panelHidden,
					vim: this.vim,
					outline: this.outline,
					values: this.values,
				}),
			);
		} catch {
			// Private windows can refuse storage; the layout still works for this visit.
		}
	}

	resizeEditor(pointerX: number, bounds: DOMRect, start = bounds.left) {
		this.editorWidth = Math.round(
			clamp(pointerX - start, MIN_EDITOR, bounds.right - start - MIN_DEVICE),
		);
	}

	resetEditor() {
		this.editorWidth = undefined;
		this.save();
	}

	resizePanel(pointerY: number, bounds: DOMRect) {
		this.panelHeight = Math.round(
			clamp(bounds.bottom - pointerY, MIN_PANEL, bounds.height - MIN_TOP),
		);
		this.panelHidden = false;
	}

	togglePanel() {
		this.panelHidden = !this.panelHidden;
		this.save();
	}

	showPanel() {
		if (!this.panelHidden) {
			return;
		}

		this.panelHidden = false;
		this.save();
	}
}

export type DragOptions = {
	move: (event: PointerEvent) => void;
	end: () => void;
	active: (active: boolean) => void;
};

/**
 * A splitter's ref: drags with pointer capture and reports each move.
 * @param options What to do on each move, at the end, and when dragging starts or stops.
 * @returns The ref callback.
 */
export function dragHandle(options: DragOptions) {
	return function attach(handle: HTMLElement) {
		function down(event: PointerEvent) {
			event.preventDefault();
			handle.setPointerCapture(event.pointerId);
			options.active(true);

			function stop() {
				handle.removeEventListener('pointermove', options.move);
				handle.removeEventListener('pointerup', stop);
				handle.removeEventListener('pointercancel', stop);
				options.active(false);
				options.end();
			}

			handle.addEventListener('pointermove', options.move);
			handle.addEventListener('pointerup', stop);
			handle.addEventListener('pointercancel', stop);
		}

		handle.addEventListener('pointerdown', down);
	};
}
