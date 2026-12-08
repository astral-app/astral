import { parseToml } from "./engine/tools.ts";

export type Argb = { a: number; r: number; g: number; b: number };
export type Palette = { tokens: Record<string, string>; raw: Record<string, string> };

export const PREVIEW_TOKENS: Record<string, string> = {
	"--bg": "BACKGROUND_BASE_LOWER",
	"--surface": "BACKGROUND_BASE_LOW",
	"--composer": "BACKGROUND_SURFACE_HIGH",
	"--card": "BACKGROUND_SURFACE_HIGH",
	"--text": "TEXT_DEFAULT",
	"--muted": "TEXT_MUTED",
	"--blurple": "BRAND_500",
	"--green": "STATUS_POSITIVE",
	"--red": "STATUS_DANGER",
	"--divider": "BORDER_SUBTLE",
};

const FALLBACK_TOKENS: Record<string, string> = {
	BACKGROUND_BASE_LOWEST: "FF121214",
	BACKGROUND_BASE_LOWER: "FF1A1A1E",
	BACKGROUND_BASE_LOW: "FF202024",
	BACKGROUND_SURFACE_HIGH: "FF242429",
	TEXT_STRONG: "FFFBFBFB",
	TEXT_DEFAULT: "FFEFEFF1",
	TEXT_MUTED: "FF96979E",
	TEXT_LINK: "FF4D96EE",
	INTERACTIVE_TEXT_DEFAULT: "FFABACB2",
	CONTROL_BRAND_FOREGROUND: "FF5865F2",
	STATUS_POSITIVE: "FF23A55A",
	STATUS_DANGER: "FFF23F43",
	BRAND_500: "FF5865F2",
	BORDER_SUBTLE: "1F97979F",
	MENTION_BACKGROUND: "3D5865F2",
};

export const EMPTY_PALETTE: Palette = { tokens: { ...FALLBACK_TOKENS }, raw: {} };

export function clampByte(value: number): number {
	return Math.max(0, Math.min(255, Math.round(value)));
}

export function parseArgb(text: unknown): Argb | undefined {
	const hex = String(text ?? "")
		.replace(/^#/, "")
		.trim();
	if (!/^(?:[0-9a-f]{6}|[0-9a-f]{8})$/i.test(hex)) return undefined;
	const value = Number.parseInt(hex, 16);
	const a = hex.length === 8 ? (value >>> 24) & 255 : 255;
	return { a, r: (value >>> 16) & 255, g: (value >>> 8) & 255, b: value & 255 };
}

function hexByte(value: number): string {
	return clampByte(value).toString(16).padStart(2, "0").toUpperCase();
}

export function argbHex(color: Argb): string {
	return `${hexByte(color.a)}${hexByte(color.r)}${hexByte(color.g)}${hexByte(color.b)}`;
}

export function rgbHex(color: Argb): string {
	return `#${hexByte(color.r)}${hexByte(color.g)}${hexByte(color.b)}`;
}

export function cssColor(color: Argb): string {
	return `rgba(${clampByte(color.r)}, ${clampByte(color.g)}, ${clampByte(color.b)}, ${(clampByte(color.a) / 255).toFixed(3)})`;
}

export function mix(first: Argb, second: Argb, amount: number): Argb {
	const weight = Math.max(0, Math.min(1, amount));
	const blend = (left: number, right: number) => left + (right - left) * weight;
	return { a: blend(first.a, second.a), r: blend(first.r, second.r), g: blend(first.g, second.g), b: blend(first.b, second.b) };
}

function rawHex(hex: string): Argb | undefined {
	const raw = hex.replace(/^#/, "");
	if (raw.length === 8) return parseArgb(`${raw.slice(6)}${raw.slice(0, 6)}`);
	return parseArgb(raw);
}

type SemanticEntry = { dark?: [string, number?] };

function semanticDark(entry: SemanticEntry | undefined, raw: Record<string, string>): string | undefined {
	const [name, opacity] = entry?.dark ?? [];
	const hex = name ? raw[name] : undefined;
	const base = hex ? rawHex(hex) : undefined;
	if (!hex || !base) return undefined;
	const ownAlpha = hex.replace(/^#/, "").length === 8;
	return argbHex({ ...base, a: ownAlpha ? base.a : 255 * (opacity ?? 1) });
}

export async function loadPalette(fetchText: (path: string) => Promise<string>): Promise<Palette> {
	const [rawText, semanticText] = await Promise.all([fetchText("palettes/discord-raw.toml"), fetchText("palettes/discord-semantic.toml")]);
	const raw = rawText ? (parseToml<{ colors?: Record<string, string> }>(rawText).colors ?? {}) : {};
	const semantic = semanticText ? (parseToml<{ colors?: Record<string, SemanticEntry> }>(semanticText).colors ?? {}) : {};
	const tokens = { ...FALLBACK_TOKENS };
	for (const [name, entry] of Object.entries(semantic)) {
		const value = semanticDark(entry, raw);
		if (value) tokens[name] = value;
	}
	const rawTokens: Record<string, string> = {};
	for (const [name, hex] of Object.entries(raw)) {
		const color = rawHex(String(hex));
		if (color) rawTokens[name] = argbHex(color);
	}
	return { tokens, raw: rawTokens };
}

export function tokenNamed(palette: Palette, name: string): string | undefined {
	return palette.tokens[name] ?? palette.raw[name] ?? FALLBACK_TOKENS[name];
}
