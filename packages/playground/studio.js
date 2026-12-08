import { loadPalette } from "./colors.js";
import { download, zip } from "./export.js";
import { applyFontPreview, emptyFontPack, fontPackFiles, renderFontPackBuilder } from "./font-pack-builder.js";
import { createGraph } from "./graph.js";
import { emptyIconPack, iconOverrides, iconPackFiles, iconPreviewScreen, renderIconPackBuilder } from "./icon-pack-builder.js";
import { element, setIconOverrides } from "./nodes.js";
import { compilePlugin, pluginBlueprints, pluginLibrary } from "./plugin-nodes.js";
import { createExamplesMenu } from "./examples-menu.js";
import { exampleDescriptions } from "./examples.js";
import { applyThemePreview, clearThemePreview, emptyTheme, slug, themeFromToml, themeTable, themeToml } from "./theme.js";
import { renderThemeForm } from "./theme-builder.js";

const VIEWS = {
	plugin: [
		["code", "Code"],
		["blueprint", "Blueprint"],
	],
	theme: [
		["form", "Builder"],
		["toml", "TOML"],
	],
	"icon-pack": [["icons", "Icons"]],
	"font-pack": [["faces", "Faces"]],
};

const HINTS = {
	plugin: "Tap a message for its menu. Settings, sheets, toasts, timers and events run your plugin for real against a simulated Discord app.",
	theme: "The phone redraws with your theme as you edit. Colours map the values Discord draws with, so one change recolours every view that uses it.",
	"icon-pack": "Your icons replace Discord's wherever the phone draws them: Settings, the message menu (tap a message) and the Icons tab.",
	"font-pack": "Every screen on the phone uses your faces. Weights you leave empty stay Discord's.",
};

const BUILT_IN_THEMES = ["astral", "ember", "mana", "soft"];
const STORAGE_PREFIX = "astral.playground.";
const SAVE_DELAY_MS = 400;

function stored(key, fallback) {
	try {
		const value = localStorage.getItem(STORAGE_PREFIX + key);
		return value === null ? fallback : JSON.parse(value);
	} catch {
		return fallback;
	}
}

function storedTheme() {
	const text = stored("theme", null);
	if (!text) return emptyTheme();
	try {
		return themeFromToml(text);
	} catch {
		return emptyTheme();
	}
}

function store(key, value) {
	try {
		localStorage.setItem(STORAGE_PREFIX + key, JSON.stringify(value));
	} catch {
		return;
	}
}

function hasThemeContent(theme) {
	return theme.colors.length > 0 || theme.gradient.length > 0 || Boolean(theme.image) || Boolean(theme.tint.color) || theme.radius !== 1 || theme.font !== 1;
}

export function createStudio({ plugin, fetchText }) {
	const phone = document.querySelector(".phone");
	const modes = document.getElementById("modes");
	const views = document.getElementById("views");
	const picker = createExamplesMenu(document.getElementById("examples"), { onPick: pickExample });
	const reset = document.getElementById("reset");
	const exporter = document.getElementById("export");
	const hint = document.getElementById("hint");
	const panes = {
		code: document.getElementById("code-pane"),
		graph: document.getElementById("graph-pane"),
		builder: document.getElementById("builder-pane"),
		toml: document.getElementById("toml-pane"),
	};
	const tomlInput = document.getElementById("toml");

	const state = {
		mode: "plugin",
		view: { plugin: "code", theme: "form", "icon-pack": "icons", "font-pack": "faces" },
		theme: storedTheme(),
		pluginGraph: stored("pluginGraph", { nodes: [], links: [] }),
		iconPack: emptyIconPack(),
		fontPack: emptyFontPack(),
		palette: { tokens: {}, raw: {} },
	};

	const graphHost = element("div", "graph-host");
	panes.graph.append(graphHost);
	let pluginGraph;
	let saving;

	function save() {
		clearTimeout(saving);
		saving = setTimeout(() => {
			store("theme", themeToml(state.theme));
			store("pluginGraph", state.pluginGraph);
		}, SAVE_DELAY_MS);
	}

	function applyPreviews() {
		if (hasThemeContent(state.theme)) applyThemePreview(phone, state.theme, state.palette);
		else clearThemePreview(phone);
		setIconOverrides(iconOverrides(state.iconPack));
		applyFontPreview(phone, state.fontPack);
		plugin.rerender();
	}

	function compilePluginGraph(graph) {
		state.pluginGraph = graph;
		plugin.setSource(compilePlugin(graph));
		save();
	}

	function ensurePluginGraph() {
		pluginGraph ??= createGraph(graphHost, { library: pluginLibrary, onChange: compilePluginGraph });
		return pluginGraph;
	}

	function themeChanged(theme, rerender) {
		state.theme = theme;
		applyPreviews();
		save();
		if (rerender) renderBuilder();
	}

	function packChanged(rerender) {
		applyPreviews();
		if (rerender) renderBuilder();
	}

	function renderBuilder() {
		if (state.mode === "theme") renderThemeForm(panes.builder, { theme: state.theme, palette: state.palette, change: themeChanged });
		if (state.mode === "icon-pack") renderIconPackBuilder(panes.builder, { pack: state.iconPack, change: (_, rerender) => packChanged(rerender) });
		if (state.mode === "font-pack") renderFontPackBuilder(panes.builder, { pack: state.fontPack, change: (_, rerender) => packChanged(rerender) });
	}

	function showView() {
		const view = state.view[state.mode];
		document.body.dataset.view = view;
		for (const pane of Object.values(panes)) pane.hidden = true;
		if (view === "code") panes.code.hidden = false;
		if (view === "blueprint") {
			panes.graph.hidden = false;
			ensurePluginGraph().load(state.pluginGraph);
		}
		if (view === "toml") {
			panes.toml.hidden = false;
			tomlInput.value = themeToml(state.theme);
		}
		if (["form", "icons", "faces"].includes(view)) {
			panes.builder.hidden = false;
			renderBuilder();
		}
		views.replaceChildren(
			...VIEWS[state.mode].map(([name, label]) => {
				const button = element("button", name === view ? "active" : "", label);
				button.type = "button";
				button.addEventListener("click", () => {
					state.view[state.mode] = name;
					showView();
				});
				return button;
			}),
		);
	}

	function pluginEntries() {
		const names = [...new Set([...Object.keys(plugin.examples), ...Object.keys(pluginBlueprints)])];
		return names.map((name) => ({
			name,
			description: exampleDescriptions[name],
			kinds: [plugin.examples[name] && "Code", pluginBlueprints[name] && "Blueprint"].filter(Boolean),
		}));
	}

	function fillPicker() {
		if (state.mode === "plugin") {
			picker.setEntries({ title: "Examples", heading: "Open an example plugin", entries: pluginEntries() });
		} else if (state.mode === "theme") {
			picker.setEntries({
				title: "Start from a theme",
				heading: "Start from a built-in theme",
				entries: BUILT_IN_THEMES.map((id) => ({ name: id, theme: id })),
			});
		} else {
			picker.setEntries({ title: "Examples", heading: "", entries: [] });
		}
	}

	function setMode(mode) {
		state.mode = mode;
		document.body.dataset.mode = mode;
		for (const button of modes.querySelectorAll("button")) button.classList.toggle("active", button.dataset.mode === mode);
		hint.textContent = HINTS[mode];
		fillPicker();
		showView();
		plugin.navigate(mode === "icon-pack" ? "icons" : mode === "theme" || mode === "font-pack" ? "chat" : plugin.route());
	}

	modes.addEventListener("click", (event) => {
		const mode = event.target.closest("button")?.dataset.mode;
		if (mode && mode !== state.mode) setMode(mode);
	});

	async function pickExample(entry) {
		if (state.mode === "plugin") {
			const blueprint = pluginBlueprints[entry.name];
			if (blueprint) state.pluginGraph = structuredClone(blueprint);
			if (plugin.examples[entry.name]) {
				plugin.loadExample(entry.name);
				if (blueprint) save();
			} else if (blueprint) {
				compilePluginGraph(state.pluginGraph);
			}
			state.view.plugin = plugin.examples[entry.name] ? "code" : "blueprint";
			showView();
			return;
		}
		if (state.mode !== "theme" || !entry.theme) return;
		const text = await fetchText(`themes/${entry.theme}.toml`);
		if (text) themeChanged(themeFromToml(text), false);
		state.view.theme = "form";
		showView();
	}

	tomlInput.addEventListener("input", () => {
		try {
			state.theme = themeFromToml(tomlInput.value);
			tomlInput.classList.remove("invalid");
			applyPreviews();
			save();
		} catch {
			tomlInput.classList.add("invalid");
		}
	});

	reset.addEventListener("click", () => {
		if (state.mode === "plugin") return plugin.reset();
		if (state.mode === "theme") {
			state.theme = emptyTheme();
			save();
		}
		if (state.mode === "icon-pack") state.iconPack = emptyIconPack();
		if (state.mode === "font-pack") state.fontPack = emptyFontPack();
		applyPreviews();
		showView();
	});

	exporter.addEventListener("click", () => {
		if (state.mode === "plugin") return plugin.exportPlugin();
		if (state.mode === "theme") {
			const id = themeTable(state.theme).id;
			return download(new Blob([themeToml(state.theme)], { type: "application/toml" }), `${id}.toml`);
		}
		if (state.mode === "icon-pack") return download(zip(iconPackFiles(state.iconPack)), `${slug(state.iconPack.name, "my-icons")}.zip`);
		download(zip(fontPackFiles(state.fontPack)), `${slug(state.fontPack.name, "my-font")}.zip`);
	});

	loadPalette(fetchText).then((palette) => {
		state.palette = palette;
		applyPreviews();
		if (state.mode === "theme") showView();
	});

	setMode("plugin");

	return {
		get mode() {
			return state.mode;
		},
		iconScreen: () => iconPreviewScreen(state.iconPack),
	};
}
