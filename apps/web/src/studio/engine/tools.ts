import type { JsonObject } from '~/json';

import type { LspMessage } from './checking';
import { engine } from './engine';
import type { StageCost } from './rust/lint-costs.gen';
import type { Line as DiffLine } from './rust/lint-diff.gen';
import type { SyncState, SyncStep } from './rust/lint-repo-sync.gen';
import type { ManifestChange } from './rust/lint-toml-update.gen';
import type { Sound } from './rust/sounds.gen';
import type { Style as SoundStyle } from './rust/sounds-styles.gen';
import type { SignatureMessage } from './rust/studio-addon-signing.gen';
import type {
	Edited,
	Hints,
	Keyboard,
	Platform as KeyboardPlatform,
	Press,
} from './rust/studio-keyboard.gen';
import type { GradientPreset, Palette, PaletteRequest } from './rust/studio-palette.gen';
import type { MotionCall, MotionEdit } from './rust/studio-motion.gen';
import type { SelectorCalls } from './rust/studio-selector.gen';
import type { RecordedTap } from './rust/studio-tap-macro.gen';
import type { Preview, Theme } from './rust/studio-theme.gen';

export type {
	DiffLine,
	ManifestChange,
	MotionCall,
	MotionEdit,
	RecordedTap,
	SelectorCalls,
	SignatureMessage,
	Sound,
	SoundStyle,
	StageCost,
	SyncStep,
};

export type Severity = 'error' | 'warning' | 'info';

export type Problem = {
	line: number;
	column?: number;
	length?: number;
	severity: Severity;
	message: string;
	fixes?: string[];
};

export type ApiEntry = {
	path: string;
	kind: 'function' | 'enum' | 'table' | 'value';
	detail: string;
	doc: string;
};

// Parsed TOML is open-ended: themes and manifests carry whatever keys their author wrote.
// oxlint-disable-next-line oxc-config/no-unsafe-dictionary-type
export type TomlTable = Record<string, unknown>;

/**
 * Reads a theme's TOML, filling what it leaves out with defaults.
 * @param text The TOML; empty for a theme that changes nothing.
 * @returns The theme. Throws on invalid TOML.
 */
export function readTheme(text: string): Theme {
	return engine.tool('theme_read', text);
}

/**
 * Writes a theme as TOML, leaving out defaults and keeping what the builder has no controls for.
 * @param theme The theme.
 * @returns Its TOML.
 */
export function writeTheme(theme: Theme): string {
	return engine.tool('theme_write', theme);
}

/**
 * The CSS that shows a theme on the simulated phone.
 * @param theme The theme.
 * @param tokens Discord's own colours, by token.
 * @returns Its CSS properties, and one loud colour for each variable it leaves alone.
 */
export function previewTheme(theme: Theme, tokens: Record<string, string>): Preview {
	return engine.tool('theme_preview', { theme, tokens });
}

/**
 * Resolves Discord's colours for one app theme.
 * @param request The palettes' TOML, the app theme and a gradient theme to tint with.
 * @returns The colours by token and by raw name.
 */
export function resolvePalette(request: PaletteRequest): Palette {
	return engine.tool('palette', request);
}

/**
 * Reads Discord's gradient themes.
 * @param text Their TOML.
 * @returns The presets, in Discord's order.
 */
export function gradientPresets(text: string): GradientPreset[] {
	return engine.tool('gradient_presets', text);
}

/**
 * The keys and size of a platform's keyboard.
 * @param platform iOS or Android.
 * @returns The keyboard.
 */
export function keyboardOf(platform: KeyboardPlatform): Keyboard {
	return engine.tool('keyboard', { platform });
}

/**
 * What a key press makes of a field.
 * @param press The key and the field's text and selection.
 * @returns The new text and caret.
 */
export function pressKey(press: Press): Edited {
	return engine.tool('keyboard_press', press);
}

/**
 * What the keyboard shows for the text before the caret.
 * @param before The text.
 * @returns Its suggestions, and whether the next letter starts a sentence.
 */
export function keyboardHints(before: string): Hints {
	return engine.tool('keyboard_hints', before);
}

/**
 * Formats Pluto source the way astral's formatter does.
 * @param source The source.
 * @returns The formatted source.
 */
export function format(source: string): string {
	return engine.tool('format', source);
}

/**
 * The indent a new line takes after the given text.
 * @param textBefore Everything before the caret.
 * @returns The indent.
 */
export function indentAfter(textBefore: string): string {
	return engine.tool('indent_after', textBefore);
}

/**
 * The indent a closing line such as `end` should have.
 * @param textBefore Everything before the line.
 * @param line The line's text.
 * @returns The indent.
 */
export function indentOf(textBefore: string, line: string): string {
	return engine.tool('indent_of', [textBefore, line]);
}

export type HighlightRun = [from: number, to: number, capture: string];

/**
 * Highlights Pluto source with astral's Rust Pluto parser.
 * @param source The source.
 * @returns Non-overlapping runs in UTF-16 offsets, each named by its highlight capture.
 */
export function highlight(source: string): HighlightRun[] {
	return engine.tool('highlight', source);
}

export type EnumLiteral = [value: string, member: string];

/**
 * Lists the SDK's enum members with their string values, so the linter can suggest `astral.X.Y` for a bare string.
 * @param sdk The SDK library's source.
 * @returns Each value with its member.
 */
export function enumLiterals(sdk: string): EnumLiteral[] {
	return engine.tool('enum_literals', sdk);
}

/**
 * Every `astral.*` path the SDK defines, as the language server reads them.
 * @param sdk The text of astral.lua.
 * @returns The entries by path.
 */
export function apiEntries(sdk: string): Map<string, ApiEntry> {
	const entries = engine.tool('api_entries', sdk) as ApiEntry[];

	return new Map(entries.map((entry) => [entry.path, entry]));
}

export type OutlinePosition = { line: number; character: number };

export type OutlineSymbol = {
	name: string;
	kind: number;
	range: { start: OutlinePosition; end: OutlinePosition };
	selectionRange: { start: OutlinePosition; end: OutlinePosition };
	children: OutlineSymbol[];
};

/**
 * The document symbols of Pluto source, nested as the language server reports them.
 * @param source The source.
 * @returns The symbols with zero-based line positions.
 */
export function outline(source: string): OutlineSymbol[] {
	return engine.tool('outline', source) as OutlineSymbol[];
}

/**
 * Lists the calls that animate a view.
 * @param source The Lua source.
 * @returns The calls in the order they are written.
 */
export function motionCalls(source: string): MotionCall[] {
	return engine.tool('motion_calls', source) as MotionCall[];
}

/**
 * Writes an animation's numbers into its call.
 * @param edit The source, which call, and its numbers.
 * @returns The source with only those numbers changed.
 */
export function motionWrite(edit: MotionEdit): string {
	return engine.tool('motion_write', edit) as string;
}

/**
 * Writes the `ui.patch` and `ui.insert` calls that target a node, cut before the parts that change per item.
 * @param id The node's accessibility id.
 * @param kind The node's type.
 * @returns The prefix and both calls.
 */
export function selectorCalls(id: string, kind: string): SelectorCalls {
	return engine.tool('selector_calls', { id, kind });
}

/**
 * Places what each hook cost in the phone on the line that registered it.
 * @param source The source.
 * @param costs Runs, total and worst milliseconds per stage.
 * @returns Info problems on the registering lines.
 */
export function costHints(source: string, costs: StageCost[]): Problem[] {
	return engine.tool('cost_hints', { source, costs });
}

/**
 * Parses TOML.
 * @param text The TOML text.
 * @returns The table.
 */
export function parseToml<T = TomlTable>(text: string): T {
	return engine.tool('toml_parse', text) as T;
}

/**
 * Writes a table as TOML.
 * @param table The table.
 * @returns The TOML text.
 */
export function stringifyToml(table: TomlTable): string {
	return engine.tool('toml_stringify', table as JsonObject);
}

/**
 * A line diff between two sources, from astral's Rust differ.
 * @param before The older source.
 * @param after The newer source.
 * @returns Every line, marked kept, added or removed.
 */
export function diffLines(before: string, after: string): DiffLine[] {
	return engine.tool('diff', [before, after]);
}

/**
 * A QR code as an SVG image, drawn by the studio's Rust engine.
 * @param text What the code holds, such as a pairing link.
 * @returns The SVG markup.
 */
export function qrSvg(text: string): string {
	return engine.tool('qr', text);
}

/**
 * The `astral.ui.insert` node that draws a Phoenix view of this kind with these props.
 * @param kind The Phoenix view type, such as `view`.
 * @param props The view's Phoenix properties by name.
 * @returns The Lua table source.
 */
export function nativeInsertLua(kind: string, props: Record<string, unknown>): string {
	return engine.tool('native_insert', [kind, props as JsonObject]);
}

/**
 * The id git gives a file with this text, as GitHub reports it for a file's `sha`.
 * @param text The file's text.
 * @returns The blob id in hex.
 */
export function gitBlobId(text: string): string {
	return engine.tool('git_blob_id', text);
}

/**
 * Which way a file syncs, from the blob id both sides last agreed on.
 * @param state The remote's blob id after the last sync and the local text's when it differs, the local text now and the remote's blob id now.
 * @returns Whether the sides already match, which side moved, or that both did.
 */
export function syncPlan(state: SyncState): SyncStep {
	return engine.tool('sync_plan', state);
}

/**
 * A plugin's manifest with only what its code outgrew changed.
 * @param change The manifest, a new name, and the API version and permissions the code needs.
 * @returns The manifest text. Throws when it doesn't parse.
 */
export function updatedManifest(change: ManifestChange): string {
	return engine.tool('manifest_update', change);
}

/**
 * A theme's file with only the values that differ from the studio's copy changed.
 * @param theirs The file.
 * @param ours The studio's copy.
 * @returns The file's new text. Throws when it doesn't parse.
 */
export function updatedTheme(theirs: string, ours: string): string {
	return engine.tool('theme_update', [theirs, ours]);
}

/**
 * A Lua skeleton that replays taps recorded on the paired phone through `astral.ui.press`.
 * @param taps The pressed accessibility ids, oldest first, with the seconds before each.
 * @returns The Lua source.
 */
export function tapMacro(taps: RecordedTap[]): string {
	return engine.tool('tap_macro', taps);
}

/**
 * The sounds the sound maker starts from.
 * @returns Each with its name and sliders.
 */
export function soundStyles(): SoundStyle[] {
	return engine.tool('sound_styles', null);
}

/**
 * A sound picked by chance, within ranges that sound good.
 * @param seed Any whole number; the same one gives the same sound.
 * @returns The sound.
 */
export function surpriseSound(seed: number): Sound {
	return engine.tool('sound_surprise', seed);
}

/**
 * Plays a sound the way one of Discord's sounds needs it, such as falling for mute, into a wav file.
 * @param sound The sound.
 * @param event The name Discord plays it under.
 * @returns The file, in base64.
 */
export function soundWav(sound: Sound, event: string): string {
	return engine.tool('sound_wav', { sound, event });
}

/**
 * The version of the addon API the studio's core has.
 * @returns The version.
 */
export function apiVersion(): string {
	return engine.tool('api_version', null) ?? '';
}

/**
 * The versions of the addon API that added something, newest first.
 * @returns The versions.
 */
export function apiVersions(): string[] {
	return engine.tool('api_versions', null);
}

/**
 * The oldest addon API a plugin works with.
 * @param source The plugin.
 * @returns The version.
 */
export function neededApi(source: string): string {
	return engine.tool('api_needed', source);
}

/**
 * The CLI's manifest rules (`whizzler astral lint`) applied to a manifest in the studio.
 * @param kind The addon kind: plugin, theme or a pack.
 * @param folder The folder it is published in.
 * @param text The manifest's TOML.
 * @returns What the CLI would report, one line each.
 */
export function manifestProblems(kind: string, folder: string, text: string): string[] {
	try {
		return engine.tool('manifest_lint', { kind, folder, text });
	} catch {
		// Before the engine loads there is nothing to compare against yet.
		return [];
	}
}

/**
 * What astral would refuse in a bundle's folder: code, a part under another ID, or no part at all.
 * @param id The bundle's ID.
 * @param files Every file in the folder, with the text of those that have it.
 * @returns One line per problem.
 */
export function bundleProblems(id: string, files: { name: string; text?: string }[]): string[] {
	const manifests = files.flatMap(({ name, text }) => (text === undefined ? [] : [[name, text]]));

	return engine.tool('bundle_lint', {
		id,
		files: files.map(({ name }) => name),
		manifests: Object.fromEntries(manifests),
	});
}

/**
 * Starts a looping GIF of the given size in the engine.
 * @param width The width in pixels.
 * @param height The height in pixels.
 */
export function clipStart(width: number, height: number): void {
	engine.tool('clip_start', { width, height });
}

/**
 * Adds one RGBA frame to the GIF being recorded.
 * @param rgba The frame's pixels, base64.
 * @param delayMs How long the frame shows.
 */
export function clipFrame(rgba: string, delayMs: number): void {
	engine.tool('clip_frame', { rgba, delay_ms: delayMs });
}

/**
 * Finishes the GIF being recorded.
 * @returns The GIF's bytes, base64.
 */
export function clipFinish(): string {
	return engine.tool('clip_finish', null).gif;
}

/**
 * The text an addon folder's signature covers, from the files' SHA-256 digests.
 * @param files Each path in the folder with its lowercase hex digest.
 * @returns The message and the files it lists.
 */
export function addonSignatureMessage(files: Record<string, string>): SignatureMessage {
	return engine.tool('addon_signature_message', { files });
}

/**
 * The `signature` file astral verifies before installing an addon.
 * @param files The signed paths and digests.
 * @param signature The base64 Ed25519 signature of the message.
 * @returns The file's TOML.
 */
export function addonSignatureDocument(files: Record<string, string>, signature: string): string {
	return engine.tool('addon_signature_document', { files, signature });
}

/**
 * A repository's index.toml with an addon added, or replaced when its id is already listed.
 * @param change The current index (empty for a new repository), the section, the addon's manifest and its base path.
 * @returns The new index.toml.
 */
export function catalogWithAddon(change: {
	index: string;
	section: string;
	manifest: string;
	base: string;
}): string {
	return engine.tool('catalog_with_addon', change);
}

export type { LspMessage };

/**
 * Sends one message to astral's language server, which runs in the studio's wasm.
 * @param message A JSON-RPC request or notification, as an editor would send over stdio.
 * @returns The replies and notifications the server wrote back, in order.
 */
export function languageServer(message: LspMessage): LspMessage[] {
	return engine.tool('language_server', message) as LspMessage[];
}
