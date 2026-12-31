import { createSignal, flush, snapshot } from 'solid-js';

import { setIconOverrides } from '~/studio/sim/icons';

import { emptyTheme, themeFromToml, themePreview, themeToml, type Theme } from './theme';
import {
	emojiImages,
	emojiPackFiles,
	emojiPackFrom,
	emptyEmojiPack,
	type EmojiPack,
} from './builders/emoji-pack';
import {
	emptyFontPack,
	fontFaceRules,
	fontPackFiles,
	fontPackFrom,
	type FontPack,
} from './builders/font-pack';
import {
	emptySoundPack,
	soundPackFiles,
	soundPackFrom,
	type SoundPack,
} from './builders/sound-pack';
import { emptyShader, shaderFiles, shaderFrom, shaderLook, type Shader } from './builders/shader';
import {
	emptyIconPack,
	iconOverrides,
	iconPackFiles,
	iconPackFrom,
	type IconPack,
} from './builders/icon-pack';
import {
	type AppTheme,
	type GradientPreset,
	loadGradientPresets,
	emptyPalette,
	loadPalette,
	type Palette,
} from './colors';
import { slug, type ZipFile } from './export';
import { manifestProblems } from './engine/tools';
import { BuilderHistory } from './builders/builder-history';
import { editable, type Editable } from './builders/editable';
import { bundleFrom, bundleManifest, emptyBundle, type Bundle } from './builders/bundle';
import { carriesParts, type BundleParts } from './builders/bundle-parts';
import type { AddonFile } from './workspace/addon-files';
import type { AddonKind } from '~/addons/types';
import type { PhonePlatform } from './session';

export type Mode = AddonKind;
export type VisualKind = Exclude<Mode, 'plugin'>;
export type View =
	| 'code'
	| 'flow'
	| 'form'
	| 'toml'
	| 'icons'
	| 'faces'
	| 'emoji'
	| 'sounds'
	| 'shader'
	| 'parts';
export type ModeEntry = { mode: Mode; label: string };
export type ViewEntry = { view: View; label: string };

export type AddonSource = { source: string; files: AddonFile[]; parts?: BundleParts };

type FetchText = (path: string) => Promise<string>;

/** The kinds of addon the studio builds. */
export const MODES: ModeEntry[] = [
	{ mode: 'plugin', label: 'Plugin' },
	{ mode: 'theme', label: 'Theme' },
	{ mode: 'icon-pack', label: 'Icon pack' },
	{ mode: 'font-pack', label: 'Font pack' },
	{ mode: 'emoji-pack', label: 'Emoji pack' },
	{ mode: 'sound-pack', label: 'Sound pack' },
	{ mode: 'shader', label: 'Shader' },
	{ mode: 'bundle', label: 'Bundle' },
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
	'sound-pack': [{ view: 'sounds', label: 'Builder' }],
	shader: [{ view: 'shader', label: 'Builder' }],
	bundle: [{ view: 'parts', label: 'Builder' }],
};

/** The themes in `themes/` a new theme can start from. */
export const BUILT_IN_THEMES = ['astral', 'ember', 'mana', 'soft'];

const DEFAULT_VIEWS: Record<Mode, View> = {
	plugin: 'code',
	theme: 'form',
	'icon-pack': 'icons',
	'font-pack': 'faces',
	'emoji-pack': 'emoji',
	'sound-pack': 'sounds',
	shader: 'shader',
	bundle: 'parts',
};

export const VISUAL_KINDS: VisualKind[] = [
	'theme',
	'icon-pack',
	'font-pack',
	'emoji-pack',
	'sound-pack',
	'shader',
	'bundle',
];

function withoutBytes(key: string, value: unknown) {
	return key === 'bytes' ? undefined : value;
}

function readsAsTheme(text: string): boolean {
	try {
		themeFromToml(text);

		return true;
	} catch {
		return false;
	}
}

function packed(files: ZipFile[]): AddonSource {
	const manifest = files.find((file) => file.name.endsWith('/manifest.toml'));

	return {
		source: manifest?.text ?? '',
		files: files.flatMap((file) =>
			file.bytes
				? [{ name: file.name.slice(file.name.indexOf('/') + 1), bytes: file.bytes }]
				: [],
		),
	};
}

/** The theme, the icon, font, emoji and sound packs, the shader and the bundle being built, and which mode and view are showing. */
export class Studio {
	#mode = createSignal<Mode>('plugin');
	#view = createSignal<Record<Mode, View>>(DEFAULT_VIEWS);
	#theme = createSignal<Theme>(this.kept('theme', emptyTheme()));
	#iconPack = createSignal<IconPack>(this.kept('icon-pack', emptyIconPack()));
	#fontPack = createSignal<FontPack>(this.kept('font-pack', emptyFontPack()));
	#emojiPack = createSignal<EmojiPack>(this.kept('emoji-pack', emptyEmojiPack()));
	#soundPack = createSignal<SoundPack>(this.kept('sound-pack', emptySoundPack()));
	#shader = createSignal<Shader>(this.kept('shader', emptyShader()));
	#shaderWorn = createSignal(false);
	#bundle = createSignal<Bundle>(this.kept('bundle', emptyBundle()));
	#palette = createSignal<Palette>(emptyPalette());
	#appTheme = createSignal<AppTheme>('dark');
	#platform: PhonePlatform = 'ios';
	#gradient = createSignal<GradientPreset | undefined>(undefined);
	#gradients = createSignal<GradientPreset[]>([]);
	#coverage = createSignal(false);
	#fetchText: FetchText | undefined;
	#themeText = createSignal('');
	#themeInvalid = createSignal(false);
	#history = new BuilderHistory(emptyBundle());

	private kept<T extends Editable>(kind: VisualKind, addon: T): T {
		return editable(addon, (edited) => {
			if (kind === this.mode) {
				this.#history.record({
					...edited,
					recorded: edited.recorded && !carriesParts(edited.before),
				});
			}
		});
	}

	/** The changes made in the open builder. */
	get edits(): BuilderHistory['edits'] {
		return this.#history.edits;
	}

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
		this.#theme[1](this.kept('theme', theme));
	}

	/** The icon pack, a store like `theme`. */
	get iconPack(): IconPack {
		return this.#iconPack[0]();
	}

	set iconPack(pack: IconPack) {
		this.#iconPack[1](this.kept('icon-pack', pack));
	}

	/** The font pack, a store like `theme`. */
	get fontPack(): FontPack {
		return this.#fontPack[0]();
	}

	set fontPack(pack: FontPack) {
		this.#fontPack[1](this.kept('font-pack', pack));
	}

	/** The emoji pack, a store like `theme`. */
	get emojiPack(): EmojiPack {
		return this.#emojiPack[0]();
	}

	set emojiPack(pack: EmojiPack) {
		this.#emojiPack[1](this.kept('emoji-pack', pack));
	}

	/** The sound pack, a store like `theme`. */
	get soundPack(): SoundPack {
		return this.#soundPack[0]();
	}

	set soundPack(pack: SoundPack) {
		this.#soundPack[1](this.kept('sound-pack', pack));
	}

	/** The shader, a store like `theme`. */
	get shader(): Shader {
		return this.#shader[0]();
	}

	set shader(shader: Shader) {
		this.#shader[1](this.kept('shader', shader));
	}

	/** The shader the phone draws, or an empty string for none. */
	get shaderLook(): string {
		return this.#shaderWorn[0]() || this.mode === 'shader' ? shaderLook(this.shader) : '';
	}

	/** The bundle, a store like `theme`. */
	get bundle(): Bundle {
		return this.#bundle[0]();
	}

	set bundle(bundle: Bundle) {
		this.#bundle[1](this.kept('bundle', bundle));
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
			this.palette = await loadPalette(this.#fetchText, preset.theme, this.#platform, preset);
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
		const { style, coverage } = themePreview(this.theme, this.palette);

		return this.coverage && this.mode === 'theme' ? { ...style, ...coverage } : style;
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
		return Object.keys(themePreview(this.theme, this.palette).coverage).length;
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

	get emojiImages(): string {
		const images = emojiImages(this.emojiPack);

		return Object.keys(images).length > 0 ? JSON.stringify(images) : '';
	}

	/** The @font-face rules that preview the font pack on the phone. */
	get fontRules(): string {
		return fontFaceRules(this.fontPack);
	}

	get currentView(): View {
		return this.view[this.mode];
	}

	/**
	 * Loads Discord's palette. Call it from an event or `onSettled`, not a component body.
	 * @param fetchText Reads a file from the studio's assets.
	 */
	async load(fetchText: FetchText): Promise<void> {
		this.#fetchText = fetchText;
		this.palette = await loadPalette(fetchText, this.appTheme);
		this.#gradients[1](await loadGradientPresets(fetchText));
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
		this.showThemeText(text);
		flush();
		this.#history.replace({ label: 'Typed TOML', burst: 'toml' }, this.theme, text);
	}

	private showThemeText(text: string): void {
		this.themeText = text;

		try {
			this.theme = themeFromToml(text);
			this.themeInvalid = false;
		} catch {
			this.themeInvalid = true;
		}
	}

	/** Forgets the changes of the addon that was open before the one in the builder now. */
	startHistory(): void {
		flush();
		const { mode } = this;

		this.#history.start(mode === 'plugin' ? emptyBundle() : this.addon(mode));
	}

	/**
	 * Goes to a point in the open builder's history.
	 * @param steps How many changes to go back, or forward when negative.
	 */
	travel(steps: number): void {
		const { mode } = this;
		const state = this.#history.travel(steps);

		if (!state || mode === 'plugin') {
			return;
		}

		this.replaceAddon(mode, state.addon);

		if (mode === 'theme' && this.currentView === 'toml') {
			this.showRestoredText(state.text);
		}

		flush();
	}

	private showRestoredText(text: string | undefined): void {
		flush();
		this.themeText = text ?? themeToml(this.theme);
		this.themeInvalid = text !== undefined && !readsAsTheme(text);
	}

	/**
	 * Takes a newer version of the open addon from another tab or computer, as a change that can be undone.
	 * @param kind What it is.
	 * @param content Its source and files.
	 */
	takeNewer(kind: VisualKind, content: AddonSource): void {
		this.wear(kind, content);
		flush();

		if (kind === this.mode) {
			this.#history.replace({ label: 'Changed in another tab or browser' }, this.addon(kind));
		}
	}

	private replaceAddon(kind: VisualKind, addon: Editable): void {
		if (kind === 'theme') {
			this.theme = addon as Theme;
		} else if (kind === 'icon-pack') {
			this.iconPack = addon as IconPack;
		} else if (kind === 'font-pack') {
			this.fontPack = addon as FontPack;
		} else if (kind === 'emoji-pack') {
			this.emojiPack = addon as EmojiPack;
		} else if (kind === 'sound-pack') {
			this.soundPack = addon as SoundPack;
		} else if (kind === 'shader') {
			this.shader = addon as Shader;
		} else {
			this.bundle = addon as Bundle;
		}
	}

	addon(kind: VisualKind): Editable {
		if (kind === 'theme') {
			return this.theme;
		}

		if (kind === 'icon-pack') {
			return this.iconPack;
		}

		if (kind === 'sound-pack') {
			return this.soundPack;
		}

		if (kind === 'shader') {
			return this.shader;
		}

		if (kind === 'bundle') {
			return this.bundle;
		}

		return kind === 'font-pack' ? this.fontPack : this.emojiPack;
	}

	/**
	 * Everything that makes up the addon of a kind, as text that changes with every edit.
	 * @param kind The kind.
	 * @returns The text to compare.
	 */
	signature(kind: VisualKind): string {
		return JSON.stringify(this.addon(kind), withoutBytes);
	}

	/**
	 * The addon of a kind as it's saved.
	 * @param kind The kind.
	 * @returns Its source and files.
	 */
	packed(kind: VisualKind): AddonSource {
		if (kind === 'theme') {
			return { source: themeToml(this.theme), files: [] };
		}

		if (kind === 'icon-pack') {
			return packed(iconPackFiles(this.iconPack));
		}

		if (kind === 'sound-pack') {
			return packed(soundPackFiles(this.soundPack));
		}

		if (kind === 'shader') {
			return packed(shaderFiles(this.shader));
		}

		if (kind === 'bundle') {
			return {
				source: bundleManifest(this.bundle),
				files: [],
				parts: structuredClone(snapshot(this.bundle.parts)),
			};
		}

		return packed(
			kind === 'font-pack' ? fontPackFiles(this.fontPack) : emojiPackFiles(this.emojiPack),
		);
	}

	/**
	 * Puts an addon on the phone and into its builder.
	 * @param kind What it is.
	 * @param content Its source and files; nothing puts an empty one there.
	 */
	wear(kind: VisualKind, content?: AddonSource): void {
		if (kind === 'theme') {
			this.theme = content ? themeFromToml(content.source) : emptyTheme();
			this.themeText = themeToml(this.theme);
			this.themeInvalid = false;
		} else if (kind === 'icon-pack') {
			this.iconPack = content ? iconPackFrom(content.source, content.files) : emptyIconPack();
		} else if (kind === 'font-pack') {
			this.fontPack = content ? fontPackFrom(content.source, content.files) : emptyFontPack();
		} else if (kind === 'sound-pack') {
			this.soundPack = content
				? soundPackFrom(content.source, content.files)
				: emptySoundPack();
		} else if (kind === 'shader') {
			this.shader = content ? shaderFrom(content.source, content.files) : emptyShader();
			this.#shaderWorn[1](Boolean(content));
		} else if (kind === 'bundle') {
			this.bundle = content ? bundleFrom(content.source, content.parts) : emptyBundle();
		} else {
			this.emojiPack = content
				? emojiPackFrom(content.source, content.files)
				: emptyEmojiPack();
		}
	}

	blank(kind: VisualKind): AddonSource {
		if (kind === 'theme') {
			return { source: themeToml(emptyTheme()), files: [] };
		}

		if (kind === 'icon-pack') {
			return packed(iconPackFiles(emptyIconPack()));
		}

		if (kind === 'sound-pack') {
			return packed(soundPackFiles(emptySoundPack()));
		}

		if (kind === 'shader') {
			return packed(shaderFiles(emptyShader()));
		}

		if (kind === 'bundle') {
			return { source: bundleManifest(emptyBundle()), files: [], parts: {} };
		}

		return packed(
			kind === 'font-pack'
				? fontPackFiles(emptyFontPack())
				: emojiPackFiles(emptyEmojiPack()),
		);
	}
}
