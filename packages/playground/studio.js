import { loadPalette } from "./colors.js";
import { download, zip } from "./export.js";
import { applyFontPreview, emptyFontPack, fontPackFiles, renderFontPackBuilder } from "./font-pack-builder.js";
import { createGraph } from "./graph.js";
import { emptyIconPack, iconOverrides, iconPackFiles, iconPreviewScreen, renderIconPackBuilder } from "./icon-pack-builder.js";
import { element, setIconOverrides } from "./nodes.js";
import { compilePlugin, pluginBlueprints, pluginLibrary } from "./plugin-nodes.js";
import { applyThemePreview, clearThemePreview, emptyTheme, slug, themeFromToml, themeTable, themeToml } from "./theme.js";
import { renderThemeForm } from "./theme-builder.js";
import { compileTheme, themeBlueprints, themeLibrary } from "./theme-nodes.js";

const VIEWS = {
	plugin: [
		["code", "Code"],
		["blueprint", "Blueprint"],
	],
	theme: [
		["form", "Builder"],
		["blueprint", "Blueprint"],
		["toml", "TOML"],
	],
	"icon-pack": [["icons", "Icons"]],
	"font-pack": [["faces", "Faces"]],
};

const HINTS = {
	plugin: "Tap a message for its menu. Settings, sheets, toasts, timers and events run your plugin for real against a simulated Discord.",
	theme: "The phone redraws with your theme as you edit. Colours map the values Discord draws with, so one change recolours every view that uses it.",
	"icon-pack": "Your icons replace Discord's wherever the phone draws them: Settings, the message menu (tap a message) and the Icons tab.",
	"font-pack": "Every screen on the phone uses your faces. Weights you leave empty stay Discord's.",
};

const BUILT_IN_THEMES = ["astral", "ember", "mana", "soft"];
const BLUEPRINT_PREFIX = "Blueprint: ";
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
	const picker = document.getElementById("example");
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
		theme: stored("theme", null) ? themeFromToml(stored("theme", "")) : emptyTheme(),
		pluginGraph: stored("pluginGraph", { nodes: [], links: [] }),
		themeGraph: stored("themeGraph", { nodes: [], links: [] }),
		iconPack: emptyIconPack(),
		fontPack: emptyFontPack(),
		palette: { tokens: {}, raw: {} },
	};

	const graphHosts = { plugin: element("div", "graph-host"), theme: element("div", "graph-host") };
	panes.graph.append(graphHosts.plugin, graphHosts.theme);
	let pluginGraph;
	let themeGraph;
	let saving;

	function save() {
		clearTimeout(saving);
		saving = setTimeout(() => {
			store("theme", themeToml(state.theme));
			store("pluginGraph", state.pluginGraph);
			store("themeGraph", state.themeGraph);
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

	function compileThemeGraph(graph) {
		state.themeGraph = graph;
		const { name, version, description } = state.theme;
		state.theme = compileTheme(graph, state.palette, { name, version, description });
		applyPreviews();
		save();
	}

	function ensurePluginGraph() {
		pluginGraph ??= createGraph(graphHosts.plugin, { library: pluginLibrary, onChange: compilePluginGraph });
		return pluginGraph;
	}

	function ensureThemeGraph() {
		const tokens = [...Object.keys(state.palette.tokens), ...Object.keys(state.palette.raw)];
		themeGraph ??= createGraph(graphHosts.theme, { library: themeLibrary, onChange: compileThemeGraph, lists: { tokens } });
		return themeGraph;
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
		graphHosts.plugin.hidden = !(state.mode === "plugin" && view === "blueprint");
		graphHosts.theme.hidden = !(state.mode === "theme" && view === "blueprint");
		if (view === "code") panes.code.hidden = false;
		if (view === "blueprint") {
			panes.graph.hidden = false;
			const graph = state.mode === "plugin" ? ensurePluginGraph() : ensureThemeGraph();
			graph.load(state.mode === "plugin" ? state.pluginGraph : state.themeGraph);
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

	function fillPicker() {
		picker.replaceChildren();
		picker.hidden = !["plugin", "theme"].includes(state.mode);
		if (state.mode === "plugin") {
			for (const name of Object.keys(plugin.examples)) picker.append(new Option(name, name));
			for (const name of Object.keys(pluginBlueprints)) picker.append(new Option(BLUEPRINT_PREFIX + name, BLUEPRINT_PREFIX + name));
		}
		if (state.mode === "theme") {
			picker.append(new Option("Start from…", ""));
			for (const id of BUILT_IN_THEMES) picker.append(new Option(`Theme: ${id}`, id));
			for (const name of Object.keys(themeBlueprints)) picker.append(new Option(BLUEPRINT_PREFIX + name, BLUEPRINT_PREFIX + name));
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

	picker.addEventListener("change", async () => {
		const value = picker.value;
		if (state.mode === "plugin") {
			if (value.startsWith(BLUEPRINT_PREFIX)) {
				state.pluginGraph = structuredClone(pluginBlueprints[value.slice(BLUEPRINT_PREFIX.length)]);
				compilePluginGraph(state.pluginGraph);
				state.view.plugin = "blueprint";
				showView();
			} else {
				plugin.loadExample(value);
				state.view.plugin = "code";
				showView();
			}
			return;
		}
		if (state.mode !== "theme" || !value) return;
		if (value.startsWith(BLUEPRINT_PREFIX)) {
			state.themeGraph = structuredClone(themeBlueprints[value.slice(BLUEPRINT_PREFIX.length)]);
			compileThemeGraph(state.themeGraph);
			state.view.theme = "blueprint";
		} else {
			const text = await fetchText(`themes/${value}.toml`);
			if (text) themeChanged(themeFromToml(text), false);
			state.view.theme = "form";
		}
		showView();
		picker.value = "";
	});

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
			state.themeGraph = { nodes: [], links: [] };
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
