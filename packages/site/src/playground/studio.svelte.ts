import { EMPTY_PALETTE, loadPalette, type Palette } from "./colors.ts";
import { download, zip } from "./export.ts";
import { setIconOverrides } from "./sim/icons.svelte.ts";
import { emptyFontPack, fontFaceRules, fontPackFiles, type FontPack } from "./studio/font-pack.ts";
import { emptyIconPack, iconOverrides, iconPackFiles, type IconPack } from "./studio/icon-pack.ts";
import { emptyTheme, slug, themeFromToml, themeStyle, themeTable, themeToml, type Theme } from "./theme.ts";

export type Mode = "plugin" | "theme" | "icon-pack" | "font-pack";
export type View = "code" | "blueprint" | "form" | "toml" | "icons" | "faces";

export const MODES: { mode: Mode; label: string }[] = [
	{ mode: "plugin", label: "Plugin" },
	{ mode: "theme", label: "Theme" },
	{ mode: "icon-pack", label: "Icon pack" },
	{ mode: "font-pack", label: "Font pack" },
];

export const VIEWS: Record<Mode, { view: View; label: string }[]> = {
	plugin: [
		{ view: "code", label: "Code" },
		{ view: "blueprint", label: "Blueprint" },
	],
	theme: [
		{ view: "form", label: "Builder" },
		{ view: "toml", label: "TOML" },
	],
	"icon-pack": [{ view: "icons", label: "Icons" }],
	"font-pack": [{ view: "faces", label: "Faces" }],
};

export const HINTS: Record<Mode, string> = {
	plugin: "Tap a message for its menu. Settings, sheets, toasts, timers and events run your plugin for real against a simulated Discord app.",
	theme: "The phone redraws with your theme as you edit. Colours map the values Discord draws with, so one change recolours every view that uses it.",
	"icon-pack": "Your icons replace Discord's wherever the phone draws them: Settings, the message menu (tap a message) and the Icons tab.",
	"font-pack": "Every screen on the phone uses your faces. Weights you leave empty stay Discord's.",
};

export const BUILT_IN_THEMES = ["astral", "ember", "mana", "soft"];

const THEME_KEY = "astral.playground.theme";

function storedTheme(): Theme {
	try {
		const text = localStorage.getItem(THEME_KEY);
		return text ? themeFromToml(JSON.parse(text) as string) : emptyTheme();
	} catch {
		return emptyTheme();
	}
}

export class Studio {
	mode = $state<Mode>("plugin");
	view = $state<Record<Mode, View>>({ plugin: "code", theme: "form", "icon-pack": "icons", "font-pack": "faces" });
	theme = $state<Theme>(emptyTheme());
	iconPack = $state<IconPack>(emptyIconPack());
	fontPack = $state<FontPack>(emptyFontPack());
	palette = $state<Palette>(EMPTY_PALETTE);
	themeText = $state("");
	themeInvalid = $state(false);

	readonly phoneStyle = $derived(themeStyle(this.theme, this.palette));
	readonly fontRules = $derived(fontFaceRules(this.fontPack));
	readonly currentView = $derived(this.view[this.mode]);

	async load(fetchText: (path: string) => Promise<string>) {
		this.theme = storedTheme();
		this.palette = await loadPalette(fetchText);
	}

	persist() {
		const text = themeToml(this.theme);
		try {
			localStorage.setItem(THEME_KEY, JSON.stringify(text));
		} catch {
			return;
		}
	}

	syncIcons() {
		setIconOverrides(iconOverrides(this.iconPack));
	}

	setView(view: View) {
		this.view[this.mode] = view;
		if (view === "toml") {
			this.themeText = themeToml(this.theme);
			this.themeInvalid = false;
		}
	}

	editThemeText(text: string) {
		this.themeText = text;
		try {
			this.theme = themeFromToml(text);
			this.themeInvalid = false;
		} catch {
			this.themeInvalid = true;
		}
	}

	async startFromTheme(id: string, fetchText: (path: string) => Promise<string>) {
		const text = await fetchText(`themes/${id}.toml`);
		if (!text) return;
		this.theme = themeFromToml(text);
		this.view.theme = "form";
	}

	reset() {
		if (this.mode === "theme") this.theme = emptyTheme();
		if (this.mode === "icon-pack") this.iconPack = emptyIconPack();
		if (this.mode === "font-pack") this.fontPack = emptyFontPack();
	}

	exportAddon() {
		if (this.mode === "theme") return download(new Blob([themeToml(this.theme)], { type: "application/toml" }), `${themeTable(this.theme).id}.toml`);
		if (this.mode === "icon-pack") return download(zip(iconPackFiles(this.iconPack)), `${slug(this.iconPack.name, "my-icons")}.zip`);
		if (this.mode === "font-pack") return download(zip(fontPackFiles(this.fontPack)), `${slug(this.fontPack.name, "my-font")}.zip`);
	}
}
