import { createSignal } from 'solid-js';

import { setIconOverrides } from '~/playground/sim/icons';

import {
	coverageStyle,
	emptyTheme,
	themeFromToml,
	themeStyle,
	themeTable,
	themeToml,
	unthemedVariables,
	type Theme,
} from './theme';
import { emptyEmojiPack, emojiImages, emojiPackFiles, type EmojiPack } from './studio/emoji-pack';
import { emptyFontPack, fontFaceRules, fontPackFiles, type FontPack } from './studio/font-pack';
import { emptyIconPack, iconOverrides, iconPackFiles, type IconPack } from './studio/icon-pack';
import {
	type AppTheme,
	EMPTY_PALETTE,
	type GradientPreset,
	loadGradientPresets,
	loadPalette,
	type Palette,
	withGradient,
} from './colors';
import { download, slug, zip } from './export';
import { manifestProblems } from './engine/tools';
import { editable } from './studio/editable';
import type { PhonePlatform } from './session';

export type Mode = 'plugin' | 'theme' | 'icon-pack' | 'font-pack' | 'emoji-pack';
export type View = 'code' | 'flow' | 'form' | 'toml' | 'icons' | 'faces' | 'emoji';
export type ModeEntry = { mode: Mode; label: string };
export type ViewEntry = { view: View; label: string };

type FetchText = (path: string) => Promise<string>;

/** The kinds of addon the playground builds. */
export const MODES: ModeEntry[] = [
	{ mode: 'plugin', label: 'Plugin' },
	{ mode: 'theme', label: 'Theme' },
	{ mode: 'icon-pack', label: 'Icon pack' },
	{ mode: 'font-pack', label: 'Font pack' },
	{ mode: 'emoji-pack', label: 'Emoji pack' },
];

/** The editor views each mode offers. */
export const VIEWS: Record<Mode, ViewEntry[]> = {
	plugin: [
		{ view: 'code', label: 'Code' },
		{ view: 'flow', label: 'Flow' },
	],
	theme: [
		{ view: 'form', label: 'Builder' },
		{ view: 'toml', label: 'TOML' },
	],
	'icon-pack': [{ view: 'icons', label: 'Builder' }],
	'font-pack': [{ view: 'faces', label: 'Builder' }],
	'emoji-pack': [{ view: 'emoji', label: 'Builder' }],
};

/** The themes in `themes/` a new theme can start from. */
export const BUILT_IN_THEMES = ['astral', 'ember', 'mana', 'soft'];

const THEME_KEY = 'astral.playground.theme';

const DEFAULT_VIEWS: Record<Mode, View> = {
	plugin: 'code',
	theme: 'form',
	'icon-pack': 'icons',
	'font-pack': 'faces',
	'emoji-pack': 'emoji',
};

function storedTheme(): Theme {
	try {
		const text = localStorage.getItem(THEME_KEY);

		return text ? themeFromToml(JSON.parse(text) as string) : emptyTheme();
	} catch {
		return emptyTheme();
	}
}

/** The theme, icon pack, font pack and emoji pack being built, and which mode and view are showing. */
export class Studio {
	#mode = createSignal<Mode>('plugin');
	#view = createSignal<Record<Mode, View>>(DEFAULT_VIEWS);
	#theme = createSignal<Theme>(editable(emptyTheme()));
	#iconPack = createSignal<IconPack>(editable(emptyIconPack()));
	#fontPack = createSignal<FontPack>(editable(emptyFontPack()));
	#emojiPack = createSignal<EmojiPack>(editable(emptyEmojiPack()));
	#palette = createSignal<Palette>(EMPTY_PALETTE);
	#appTheme = createSignal<AppTheme>('dark');
	#platform: PhonePlatform = 'ios';
	#gradient = createSignal<GradientPreset | undefined>(undefined);
	#gradients = createSignal<GradientPreset[]>([]);
	#coverage = createSignal(false);
	#fetchText: FetchText | undefined;
	#themeText = createSignal('');
	#themeInvalid = createSignal(false);

	get mode(): Mode {
		return this.#mode[0]();
	}

	set mode(mode: Mode) {
		this.#mode[1](mode);
	}

	/** The view each mode last showed. */
	get view(): Record<Mode, View> {
		return this.#view[0]();
	}

	/** The theme, a store: edit it with `edit` from `studio/editable`, or replace it whole. */
	get theme(): Theme {
		return this.#theme[0]();
	}

	set theme(theme: Theme) {
		this.#theme[1](editable(theme));
	}

	/** The icon pack, a store like `theme`. */
	get iconPack(): IconPack {
		return this.#iconPack[0]();
	}

	set iconPack(pack: IconPack) {
		this.#iconPack[1](editable(pack));
	}

	/** The font pack, a store like `theme`. */
	get fontPack(): FontPack {
		return this.#fontPack[0]();
	}

	set fontPack(pack: FontPack) {
		this.#fontPack[1](editable(pack));
	}

	/** The emoji pack, a store like `theme`. */
	get emojiPack(): EmojiPack {
		return this.#emojiPack[0]();
	}

	set emojiPack(pack: EmojiPack) {
		this.#emojiPack[1](editable(pack));
	}

	get appTheme(): AppTheme {
		return this.#appTheme[0]();
	}

	/**
	 * Recolours the phone with one of Discord's app themes.
	 * @param theme The app theme to show.
	 */
	async showAppTheme(theme: AppTheme): Promise<void> {
		this.#appTheme[1](theme);
		this.#gradient[1](undefined);

		if (this.#fetchText) {
			this.palette = await loadPalette(this.#fetchText, theme, this.#platform);
		}
	}

	/**
	 * Reloads the palette from the Phoenix tokens of another phone platform, keeping the theme shown.
	 * @param platform The phone platform the simulator shows.
	 */
	async showPlatform(platform: PhonePlatform): Promise<void> {
		this.#platform = platform;
		const gradient = this.gradient;

		await (gradient ? this.showGradient(gradient) : this.showAppTheme(this.appTheme));
	}

	get gradient(): GradientPreset | undefined {
		return this.#gradient[0]();
	}

	get gradients(): GradientPreset[] {
		return this.#gradients[0]();
	}

	/**
	 * Recolours the phone with one of Discord's Nitro gradient themes.
	 * @param preset The gradient theme to show.
	 */
	async showGradient(preset: GradientPreset): Promise<void> {
		this.#appTheme[1](preset.theme);
		this.#gradient[1](preset);

		if (this.#fetchText) {
			this.palette = withGradient(
				await loadPalette(this.#fetchText, preset.theme, this.#platform),
				preset,
			);
		}
	}

	get palette(): Palette {
		return this.#palette[0]();
	}

	set palette(palette: Palette) {
		this.#palette[1](palette);
	}

	/** The TOML view's text, which may not parse. */
	get themeText(): string {
		return this.#themeText[0]();
	}

	set themeText(text: string) {
		this.#themeText[1](text);
	}

	get themeInvalid(): boolean {
		return this.#themeInvalid[0]();
	}

	set themeInvalid(invalid: boolean) {
		this.#themeInvalid[1](invalid);
	}

	/** The CSS variables that preview the theme on the phone. */
	get phoneStyle(): Record<string, string> {
		const style = themeStyle(this.theme, this.palette);

		return this.coverage && this.mode === 'theme'
			? { ...style, ...coverageStyle(this.theme, this.palette) }
			: style;
	}

	/** Whether the phone paints the colours the theme leaves unchanged in one loud colour. */
	get coverage(): boolean {
		return this.#coverage[0]();
	}

	set coverage(on: boolean) {
		this.#coverage[1](on);
	}

	/** How many of the phone's colours the theme leaves as Discord draws them. */
	get unthemedCount(): number {
		return unthemedVariables(this.theme, this.palette).length;
	}

	/** The theme as TOML, for core to restyle Discord's real screens with. */
	get themeSource(): string {
		return themeToml(this.theme);
	}

	/** What the client's own manifest check rejects in the theme; export refuses while any remain. */
	get themeProblems(): string[] {
		return manifestProblems('theme', this.themeFolder, themeToml(this.theme));
	}

	/** The folder the theme ships in, named after it. */
	get themeFolder(): string {
		return slug(this.theme.name, 'my-theme');
	}

	/** The emoji pack's images as JSON, codepoints to URL, while the emoji pack is showing, else empty. */
	get emojiImages(): string {
		return this.mode === 'emoji-pack' ? JSON.stringify(emojiImages(this.emojiPack)) : '';
	}

	/** The @font-face rules that preview the font pack on the phone. */
	get fontRules(): string {
		return fontFaceRules(this.fontPack);
	}

	get currentView(): View {
		return this.view[this.mode];
	}

	/**
	 * Restores the saved theme and loads Discord's palette. Call it from an event or `onSettled`, not a component body.
	 * @param fetchText Reads a file from the playground's assets.
	 */
	async load(fetchText: FetchText): Promise<void> {
		this.theme = storedTheme();
		this.#fetchText = fetchText;
		this.palette = await loadPalette(fetchText, this.appTheme);
		this.#gradients[1](await loadGradientPresets(fetchText));
	}

	/** Saves the theme to localStorage. */
	persist(): void {
		const text = themeToml(this.theme);

		try {
			localStorage.setItem(THEME_KEY, JSON.stringify(text));
		} catch {
			// Storage full or blocked: the theme stays in memory.
		}
	}

	/** Points the phone's icons at the pack's images. */
	syncIcons(): void {
		setIconOverrides(iconOverrides(this.iconPack));
	}

	/**
	 * Shows a view in the current mode; the TOML view starts from the theme as it is.
	 * @param view The view.
	 */
	setView(view: View): void {
		const mode = this.mode;

		this.#view[1]((views) => ({ ...views, [mode]: view }));

		if (!(view === 'toml')) {
			return;
		}

		this.themeText = themeToml(this.theme);
		this.themeInvalid = false;
	}

	/**
	 * Takes the TOML view's text, applying it to the theme when it parses.
	 * @param text The edited TOML.
	 */
	editThemeText(text: string): void {
		this.themeText = text;

		try {
			this.theme = themeFromToml(text);
			this.themeInvalid = false;
		} catch {
			this.themeInvalid = true;
		}
	}

	/**
	 * Replaces the theme with a built-in one and opens the builder.
	 * @param id One of `BUILT_IN_THEMES`.
	 * @param fetchText Reads a file from the playground's assets.
	 */
	async startFromTheme(id: string, fetchText: FetchText): Promise<void> {
		const text = await fetchText(`themes/${id}.toml`);

		if (!text) {
			return;
		}

		this.theme = themeFromToml(text);
		this.#view[1]((views) => ({ ...views, theme: 'form' }));
	}

	/** Clears the current mode's addon. */
	reset(): void {
		if (this.mode === 'theme') {
			this.theme = emptyTheme();
		}

		if (this.mode === 'icon-pack') {
			this.iconPack = emptyIconPack();
		}

		if (this.mode === 'font-pack') {
			this.fontPack = emptyFontPack();
		}

		if (this.mode === 'emoji-pack') {
			this.emojiPack = emptyEmojiPack();
		}
	}

	/**
	 * Downloads the current mode's addon: a theme's TOML, or a pack's zip. A theme the client
	 * would reject opens in the TOML view with its problems instead.
	 * @returns Whether the addon was downloaded.
	 */
	exportAddon(): boolean {
		if (this.mode === 'theme' && this.themeProblems.length > 0) {
			this.setView('toml');

			return false;
		}

		if (this.mode === 'theme') {
			download(
				new Blob([themeToml(this.theme)], { type: 'application/toml' }),
				`${themeTable(this.theme).id}.toml`,
			);
		} else if (this.mode === 'icon-pack') {
			download(
				zip(iconPackFiles(this.iconPack)),
				`${slug(this.iconPack.name, 'my-icons')}.zip`,
			);
		} else if (this.mode === 'font-pack') {
			download(
				zip(fontPackFiles(this.fontPack)),
				`${slug(this.fontPack.name, 'my-font')}.zip`,
			);
		} else if (this.mode === 'emoji-pack') {
			download(
				zip(emojiPackFiles(this.emojiPack)),
				`${slug(this.emojiPack.name, 'my-emoji')}.zip`,
			);
		}

		return true;
	}
}
