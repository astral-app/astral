import { parseToml } from "./toml.js";

export const PREVIEW_TOKENS = {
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

const FALLBACK_TOKENS = {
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

export function clampByte(value) {
	return Math.max(0, Math.min(255, Math.round(value)));
}

export function parseArgb(text) {
	const hex = String(text ?? "").replace(/^#/, "").trim();
	if (/^[0-9a-f]{8}$/i.test(hex)) {
		const value = Number.parseInt(hex, 16);
		return { a: (value >>> 24) & 255, r: (value >>> 16) & 255, g: (value >>> 8) & 255, b: value & 255 };
	}
	if (/^[0-9a-f]{6}$/i.test(hex)) {
		const value = Number.parseInt(hex, 16);
		return { a: 255, r: (value >>> 16) & 255, g: (value >>> 8) & 255, b: value & 255 };
	}
	return undefined;
}

function hexByte(value) {
	return clampByte(value).toString(16).padStart(2, "0").toUpperCase();
}

export function argbHex(color) {
	return `${hexByte(color.a)}${hexByte(color.r)}${hexByte(color.g)}${hexByte(color.b)}`;
}

export function rgbHex(color) {
	return `#${hexByte(color.r)}${hexByte(color.g)}${hexByte(color.b)}`;
}

export function cssColor(color) {
	return `rgba(${clampByte(color.r)}, ${clampByte(color.g)}, ${clampByte(color.b)}, ${(clampByte(color.a) / 255).toFixed(3)})`;
}

export function mix(first, second, amount) {
	const weight = Math.max(0, Math.min(1, amount));
	const blend = (left, right) => left + (right - left) * weight;
	return { a: blend(first.a, second.a), r: blend(first.r, second.r), g: blend(first.g, second.g), b: blend(first.b, second.b) };
}

function rawHex(hex) {
	const raw = String(hex).replace(/^#/, "");
	if (raw.length === 8) return parseArgb(`${raw.slice(6)}${raw.slice(0, 6)}`);
	return parseArgb(raw);
}

function semanticDark(entry, raw) {
	const [name, opacity] = entry?.dark ?? [];
	const hex = raw[name];
	const base = hex ? rawHex(hex) : undefined;
	if (!base) return undefined;
	const ownAlpha = String(hex).replace(/^#/, "").length === 8;
	return argbHex({ ...base, a: ownAlpha ? base.a : 255 * (opacity ?? 1) });
}

export async function loadPalette(fetchText) {
	const [rawText, semanticText] = await Promise.all([fetchText("palettes/discord-raw.toml"), fetchText("palettes/discord-semantic.toml")]);
	const raw = rawText ? parseToml(rawText).colors ?? {} : {};
	const semantic = semanticText ? parseToml(semanticText).colors ?? {} : {};
	const tokens = { ...FALLBACK_TOKENS };
	for (const [name, entry] of Object.entries(semantic)) {
		const value = semanticDark(entry, raw);
		if (value) tokens[name] = value;
	}
	const rawTokens = {};
	for (const [name, hex] of Object.entries(raw)) {
		const color = rawHex(hex);
		if (color) rawTokens[name] = argbHex(color);
	}
	return { tokens, raw: rawTokens };
}

export function tokenNamed(palette, name) {
	return palette.tokens[name] ?? palette.raw[name] ?? FALLBACK_TOKENS[name];
}
