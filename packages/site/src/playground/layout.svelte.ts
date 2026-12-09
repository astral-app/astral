const STORAGE_KEY = "astral.playground.layout";
const MIN_EDITOR = 320;
const MIN_DEVICE = 300;
const MIN_PANEL = 120;
const MIN_TOP = 240;
const DEFAULT_PANEL = 240;

type Stored = { editorWidth?: number; panelHeight?: number; panelHidden?: boolean; panelClosed?: boolean; deviceHidden?: boolean };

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
	deviceHidden = $state(false);
	resizing = $state(false);

	constructor() {
		const stored = readStored();
		this.editorWidth = stored.editorWidth;
		this.panelHeight = stored.panelHeight ?? DEFAULT_PANEL;
		this.panelHidden = stored.panelHidden ?? false;
		this.panelClosed = stored.panelClosed ?? false;
		this.deviceHidden = stored.deviceHidden ?? false;
	}

	save() {
		try {
			localStorage.setItem(STORAGE_KEY, JSON.stringify({ editorWidth: this.editorWidth, panelHeight: this.panelHeight, panelHidden: this.panelHidden, panelClosed: this.panelClosed, deviceHidden: this.deviceHidden }));
		} catch {
			return;
		}
	}

	resizeEditor(pointerX: number, bounds: DOMRect, start = bounds.left) {
		this.editorWidth = Math.round(clamp(pointerX - start, MIN_EDITOR, bounds.right - start - MIN_DEVICE));
		this.deviceHidden = false;
	}

	toggleDevice() {
		this.deviceHidden = !this.deviceHidden;
		this.save();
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

export type Drag<T> = { start: () => T | undefined; move: (event: PointerEvent, measured: T) => void; end: () => void; active: (active: boolean) => void };

export function dragHandle<T>({ start, move, end, active }: Drag<T>) {
	return (handle: HTMLElement) => {
		function down(event: PointerEvent) {
			const measured = start();
			if (measured === undefined) return;
			event.preventDefault();
			handle.setPointerCapture(event.pointerId);
			active(true);
			let latest: PointerEvent | undefined;
			let frame = 0;
			const flush = () => {
				frame = 0;
				if (latest) move(latest, measured);
				latest = undefined;
			};
			const track = (next: PointerEvent) => {
				latest = next;
				if (!frame) frame = requestAnimationFrame(flush);
			};
			const stop = () => {
				if (frame) cancelAnimationFrame(frame);
				flush();
				handle.removeEventListener("pointermove", track);
				handle.removeEventListener("pointerup", stop);
				handle.removeEventListener("pointercancel", stop);
				active(false);
				end();
			};
			handle.addEventListener("pointermove", track);
			handle.addEventListener("pointerup", stop);
			handle.addEventListener("pointercancel", stop);
		}
		handle.addEventListener("pointerdown", down);
		return () => handle.removeEventListener("pointerdown", down);
	};
}
