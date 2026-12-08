import { PREVIEW_TOKENS, cssColor, mix, parseArgb, tokenNamed } from "./colors.js";
import { parseToml, stringifyToml } from "./toml.js";

export const SURFACES = ["backgrounds", "text", "accents"];

export function slug(name, fallback) {
	return (
		String(name ?? "")
			.toLowerCase()
			.replace(/[^a-z0-9]+/g, "-")
			.replace(/^-|-$/g, "") || fallback
	);
}

export function emptyTheme() {
	return {
		name: "My Theme",
		version: "0.0.1",
		description: "Made in the astral playground.",
		colors: [],
		gradient: [],
		image: "",
		opacity: 1,
		tint: { color: "", saturation: 0.4, neutral: 0.3 },
		surfaces: { backgrounds: { color: "", saturation: 0 }, text: { color: "", saturation: 0 }, accents: { color: "", saturation: 0 } },
		radius: 1,
		font: 1,
	};
}

function surfaceTables(theme) {
	const tables = {};
	for (const name of SURFACES) {
		const surface = theme.surfaces[name];
		if (surface?.color) tables[name] = { color: surface.color, saturation: surface.saturation };
	}
	return tables;
}

export function themeTable(theme) {
	const table = {
		id: slug(theme.name, "my-theme"),
		name: theme.name,
		version: theme.version,
		description: theme.description,
	};
	const colors = Object.fromEntries(theme.colors.filter((entry) => parseArgb(entry.from) && parseArgb(entry.to)).map((entry) => [entry.from.toUpperCase(), entry.to.toUpperCase()]));
	if (Object.keys(colors).length > 0) table.colors = colors;
	const background = {};
	if (theme.gradient.length > 0) background.gradient = theme.gradient;
	if (theme.image) {
		background.image = theme.image;
		background.opacity = theme.opacity;
	}
	if (Object.keys(background).length > 0) table.background = background;
	if (theme.tint.color) table.tint = { color: theme.tint.color, saturation: theme.tint.saturation, neutral: theme.tint.neutral, ...surfaceTables(theme) };
	if (theme.radius !== 1) table.radius = { scale: theme.radius };
	if (theme.font !== 1) table.font = { scale: theme.font };
	return table;
}

export function themeToml(theme) {
	return stringifyToml(themeTable(theme));
}

export function themeFromToml(text) {
	const table = parseToml(text);
	const theme = emptyTheme();
	theme.name = table.name ?? theme.name;
	theme.version = table.version ?? theme.version;
	theme.description = table.description ?? theme.description;
	theme.colors = Object.entries(table.colors ?? {}).map(([from, to]) => ({ from, to: String(to) }));
	theme.gradient = (table.background?.gradient ?? []).map(String);
	theme.image = table.background?.image ?? "";
	theme.opacity = table.background?.opacity ?? 1;
	const tint = table.tint ?? {};
	theme.tint = { color: tint.color ?? "", saturation: tint.saturation ?? 0.4, neutral: tint.neutral ?? 0.3 };
	for (const name of SURFACES) theme.surfaces[name] = { color: tint[name]?.color ?? "", saturation: tint[name]?.saturation ?? 0 };
	theme.radius = table.radius?.scale ?? 1;
	theme.font = table.font?.scale ?? 1;
	return theme;
}

const SURFACE_OF = {
	"--bg": "backgrounds",
	"--surface": "backgrounds",
	"--composer": "backgrounds",
	"--card": "backgrounds",
	"--divider": "backgrounds",
	"--text": "text",
	"--muted": "text",
	"--blurple": "accents",
	"--green": "accents",
	"--red": "accents",
};

function tinted(color, theme, variable) {
	const surface = theme.surfaces[SURFACE_OF[variable]];
	const own = surface?.color ? parseArgb(surface.color) : undefined;
	if (own) return mix(color, { ...own, a: color.a }, surface.saturation);
	const base = theme.tint.color ? parseArgb(theme.tint.color) : undefined;
	if (!base || SURFACE_OF[variable] === "accents") return color;
	return mix(color, { ...base, a: color.a }, theme.tint.saturation * theme.tint.neutral);
}

function previewColor(theme, palette, variable, token) {
	const original = tokenNamed(palette, token);
	const mapped = theme.colors.find((entry) => entry.from.toUpperCase() === original);
	const explicit = mapped ? parseArgb(mapped.to) : undefined;
	if (explicit) return explicit;
	const color = parseArgb(original);
	return color ? tinted(color, theme, variable) : undefined;
}

function backgroundLayers(theme, base) {
	const layers = [];
	if (theme.image) {
		const veil = `color-mix(in srgb, ${base} ${Math.round((1 - theme.opacity) * 100)}%, transparent)`;
		layers.push(`linear-gradient(${veil}, ${veil})`, `center / cover no-repeat url(${JSON.stringify(theme.image)})`);
	}
	const stops = theme.gradient.map((stop) => parseArgb(stop)).filter(Boolean);
	if (stops.length > 1) layers.push(`linear-gradient(180deg, ${stops.map(cssColor).join(", ")})`);
	else if (stops.length === 1) layers.push(`linear-gradient(${cssColor(stops[0])}, ${cssColor(stops[0])})`);
	return layers;
}

export function applyThemePreview(phone, theme, palette) {
	clearThemePreview(phone);
	if (!theme || !palette) return;
	let base = "var(--bg)";
	for (const [variable, token] of Object.entries(PREVIEW_TOKENS)) {
		const color = previewColor(theme, palette, variable, token);
		if (!color) continue;
		phone.style.setProperty(variable, cssColor(color));
		if (variable === "--bg") base = cssColor(color);
	}
	const layers = backgroundLayers(theme, base);
	if (layers.length > 0) phone.style.background = layers.join(", ");
	phone.style.setProperty("--font-scale", String(theme.font));
	phone.style.setProperty("--radius-scale", String(theme.radius));
	phone.classList.add("themed");
}

export function clearThemePreview(phone) {
	for (const variable of [...Object.keys(PREVIEW_TOKENS), "--font-scale", "--radius-scale"]) phone.style.removeProperty(variable);
	phone.style.removeProperty("background");
	phone.classList.remove("themed");
}
