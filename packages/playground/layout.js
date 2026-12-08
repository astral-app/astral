const STORAGE_KEY = "astral.playground.layout";
const MIN_EDITOR = 320;
const MIN_DEVICE = 300;
const MIN_PANEL = 120;
const MIN_TOP = 240;

function readLayout() {
	try {
		return JSON.parse(localStorage.getItem(STORAGE_KEY)) ?? {};
	} catch {
		return {};
	}
}

function writeLayout(layout) {
	try {
		localStorage.setItem(STORAGE_KEY, JSON.stringify(layout));
	} catch {
		return;
	}
}

function clamp(value, low, high) {
	return Math.max(low, Math.min(high, value));
}

function drag(handle, onMove, onEnd) {
	handle.addEventListener("pointerdown", (event) => {
		event.preventDefault();
		handle.setPointerCapture(event.pointerId);
		document.body.classList.add("resizing");
		const move = (moved) => onMove(moved);
		const stop = () => {
			handle.removeEventListener("pointermove", move);
			handle.removeEventListener("pointerup", stop);
			handle.removeEventListener("pointercancel", stop);
			document.body.classList.remove("resizing");
			onEnd();
		};
		handle.addEventListener("pointermove", move);
		handle.addEventListener("pointerup", stop);
		handle.addEventListener("pointercancel", stop);
	});
}

export function attachLayout({ workspace, top, editorSplit, panelSplit, panelToggle, onPanelShown }) {
	const layout = readLayout();

	function applyEditorWidth() {
		if (!layout.editorWidth) {
			workspace.style.removeProperty("--editor-column");
			workspace.style.removeProperty("--device-column");
			return;
		}
		workspace.style.setProperty("--editor-column", `${layout.editorWidth}px`);
		workspace.style.setProperty("--device-column", `minmax(${MIN_DEVICE}px, 1fr)`);
	}

	function applyPanel() {
		document.body.dataset.panel = layout.panelHidden ? "hidden" : "shown";
		workspace.style.setProperty("--panel-height", `${layout.panelHeight ?? 240}px`);
		panelToggle.setAttribute("aria-expanded", String(!layout.panelHidden));
		panelToggle.title = layout.panelHidden ? "Show panel (⌘J)" : "Hide panel (⌘J)";
	}

	function setPanelHidden(hidden) {
		layout.panelHidden = hidden;
		applyPanel();
		writeLayout(layout);
		if (!hidden) onPanelShown?.();
	}

	drag(
		editorSplit,
		(event) => {
			const bounds = top.getBoundingClientRect();
			layout.editorWidth = Math.round(clamp(event.clientX - bounds.left, MIN_EDITOR, bounds.width - MIN_DEVICE));
			applyEditorWidth();
		},
		() => writeLayout(layout),
	);
	editorSplit.addEventListener("dblclick", () => {
		delete layout.editorWidth;
		applyEditorWidth();
		writeLayout(layout);
	});

	drag(
		panelSplit,
		(event) => {
			const bounds = workspace.getBoundingClientRect();
			layout.panelHeight = Math.round(clamp(bounds.bottom - event.clientY, MIN_PANEL, bounds.height - MIN_TOP));
			if (layout.panelHidden) layout.panelHidden = false;
			applyPanel();
		},
		() => writeLayout(layout),
	);

	panelToggle.addEventListener("click", () => setPanelHidden(!layout.panelHidden));
	document.addEventListener("keydown", (event) => {
		if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "j") {
			event.preventDefault();
			setPanelHidden(!layout.panelHidden);
		}
	});

	applyEditorWidth();
	applyPanel();
	return { showPanel: () => layout.panelHidden && setPanelHidden(false) };
}
