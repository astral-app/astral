const STORAGE_KEY = "astral.playground.layout";
const MIN_EDITOR = 320;
const MIN_DEVICE = 300;
const MIN_PANEL = 120;
const MIN_TOP = 240;
const DEFAULT_PANEL = 240;

type Stored = { editorWidth?: number; panelHeight?: number; panelHidden?: boolean; panelClosed?: boolean };

function readStored(): Stored {
	try {
		return (JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as Stored) ?? {};
	} catch {
		return {};
	}
}

function clamp(value: number, low: number, high: number): number {
	return Math.max(low, Math.min(high, value));
}

export class Layout {
	editorWidth = $state<number | undefined>();
	panelHeight = $state(DEFAULT_PANEL);
	panelHidden = $state(false);
	panelClosed = $state(false);
	resizing = $state(false);

	constructor() {
		const stored = readStored();
		this.editorWidth = stored.editorWidth;
		this.panelHeight = stored.panelHeight ?? DEFAULT_PANEL;
		this.panelHidden = stored.panelHidden ?? false;
		this.panelClosed = stored.panelClosed ?? false;
	}

	save() {
		try {
			localStorage.setItem(STORAGE_KEY, JSON.stringify({ editorWidth: this.editorWidth, panelHeight: this.panelHeight, panelHidden: this.panelHidden, panelClosed: this.panelClosed }));
		} catch {
			return;
		}
	}

	resizeEditor(pointerX: number, bounds: DOMRect, start = bounds.left) {
		this.editorWidth = Math.round(clamp(pointerX - start, MIN_EDITOR, bounds.right - start - MIN_DEVICE));
	}

	resetEditor() {
		this.editorWidth = undefined;
		this.save();
	}

	resizePanel(pointerY: number, bounds: DOMRect) {
		this.panelHeight = Math.round(clamp(bounds.bottom - pointerY, MIN_PANEL, bounds.height - MIN_TOP));
		this.panelHidden = false;
	}

	togglePanel() {
		if (this.panelClosed) this.panelClosed = false;
		else this.panelHidden = !this.panelHidden;
		this.save();
	}

	closePanel() {
		this.panelClosed = true;
		this.save();
	}

	showPanel() {
		if (!this.panelHidden && !this.panelClosed) return;
		this.panelHidden = false;
		this.panelClosed = false;
		this.save();
	}
}

export function dragHandle(onMove: (event: PointerEvent) => void, onEnd: () => void, onActive: (active: boolean) => void) {
	return (handle: HTMLElement) => {
		function down(event: PointerEvent) {
			event.preventDefault();
			handle.setPointerCapture(event.pointerId);
			onActive(true);
			const stop = () => {
				handle.removeEventListener("pointermove", onMove);
				handle.removeEventListener("pointerup", stop);
				handle.removeEventListener("pointercancel", stop);
				onActive(false);
				onEnd();
			};
			handle.addEventListener("pointermove", onMove);
			handle.addEventListener("pointerup", stop);
			handle.addEventListener("pointercancel", stop);
		}
		handle.addEventListener("pointerdown", down);
		return () => handle.removeEventListener("pointerdown", down);
	};
}
