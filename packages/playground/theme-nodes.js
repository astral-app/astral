import { argbHex, mix, parseArgb, rgbHex, tokenNamed } from "./colors.js";
import { SURFACES } from "./theme.js";

const SOURCE = "#0f766e";
const ADJUST = "#2563eb";
const OUTPUT = "#c2410c";
const MAX_DEPTH = 64;
const BLACK = { a: 255, r: 0, g: 0, b: 0 };
const WHITE = { a: 255, r: 255, g: 255, b: 255 };

const colorPin = (name, label, value = "#5865f2") => ({ name, label, kind: "color", control: { type: "color", default: value } });
const amountPin = (name, label, value = 0.5) => ({ name, label, kind: "number", control: { type: "number", default: value, step: 0.05 } });
const field = (name, label, type, value, extra = {}) => ({ name, label, control: { type, default: value, ...extra } });
const out = (name = "color", label = "", kind = "color") => ({ name, label, kind });
const tokenField = (value) => field("token", "Token", "text", value, { list: "tokens", placeholder: "TEXT_DEFAULT" });

const types = {
	token: {
		title: "Discord colour",
		color: SOURCE,
		description: "A Discord token or raw colour, as Discord draws it in the dark theme",
		fields: [tokenField("BRAND_500")],
		outputs: [out()],
		evaluate: (_, values, palette) => parseArgb(tokenNamed(palette, values.token)) ?? WHITE,
	},
	pick: {
		title: "Colour",
		color: SOURCE,
		fields: [field("color", "Colour", "color", "#f97316"), field("alpha", "Opacity", "number", 1, { step: 0.05 })],
		outputs: [out()],
		evaluate: (_, values) => ({ ...(parseArgb(values.color) ?? WHITE), a: 255 * (Number(values.alpha ?? 1) || 0) }),
	},
	mix: {
		title: "Mix",
		color: ADJUST,
		inputs: [colorPin("a", "A", "#5865f2"), colorPin("b", "B", "#f97316"), amountPin("amount", "Amount")],
		outputs: [out()],
		evaluate: (input) => mix(input("a"), input("b"), input("amount")),
	},
	lighten: {
		title: "Lighten",
		color: ADJUST,
		inputs: [colorPin("a", "Colour"), amountPin("amount", "Amount", 0.2)],
		outputs: [out()],
		evaluate: (input) => {
			const color = input("a");
			return { ...mix(color, WHITE, input("amount")), a: color.a };
		},
	},
	darken: {
		title: "Darken",
		color: ADJUST,
		inputs: [colorPin("a", "Colour"), amountPin("amount", "Amount", 0.2)],
		outputs: [out()],
		evaluate: (input) => {
			const color = input("a");
			return { ...mix(color, BLACK, input("amount")), a: color.a };
		},
	},
	opacity: {
		title: "Set opacity",
		color: ADJUST,
		inputs: [colorPin("a", "Colour"), amountPin("amount", "Opacity", 0.24)],
		outputs: [out()],
		evaluate: (input) => ({ ...input("a"), a: 255 * Math.max(0, Math.min(1, input("amount"))) }),
	},
	recolor: {
		title: "Recolour token",
		color: OUTPUT,
		description: "Every place Discord draws this token's colour uses the new one",
		fields: [tokenField("BRAND_500")],
		inputs: [colorPin("color", "New colour", "#f97316")],
		apply: (theme, input, values, palette) => {
			const from = tokenNamed(palette, values.token);
			if (from) theme.colors.push({ from, to: argbHex(input("color")) });
		},
	},
	recolor_raw: {
		title: "Recolour ARGB",
		color: OUTPUT,
		fields: [field("from", "ARGB", "text", "FF5865F2", { placeholder: "AARRGGBB" })],
		inputs: [colorPin("color", "New colour", "#f97316")],
		apply: (theme, input, values) => {
			if (parseArgb(values.from)) theme.colors.push({ from: String(values.from).toUpperCase(), to: argbHex(input("color")) });
		},
	},
	gradient: {
		title: "Background gradient",
		color: OUTPUT,
		inputs: [colorPin("top", "Top", "#2a120b"), colorPin("bottom", "Bottom", "#1a0c08")],
		apply: (theme, input) => {
			theme.gradient = [rgbHex(input("top")), rgbHex(input("bottom"))];
		},
	},
	image: {
		title: "Background image",
		color: OUTPUT,
		fields: [field("url", "Image URL", "text", "", { placeholder: "https://…" }), field("opacity", "Opacity", "number", 0.4, { step: 0.05 })],
		apply: (theme, _, values) => {
			theme.image = values.url ?? "";
			theme.opacity = Number(values.opacity ?? 1);
		},
	},
	tint: {
		title: "Tint",
		color: OUTPUT,
		description: "Shifts Discord's neutral greys toward a colour",
		inputs: [colorPin("color", "Colour", "#f97316")],
		fields: [field("saturation", "Saturation", "number", 0.4, { step: 0.05 }), field("neutral", "Neutral", "number", 0.3, { step: 0.05 })],
		apply: (theme, input, values) => {
			theme.tint = { color: rgbHex(input("color")), saturation: Number(values.saturation), neutral: Number(values.neutral) };
		},
	},
	surface: {
		title: "Surface tint",
		color: OUTPUT,
		fields: [field("surface", "Surface", "select", "text", { options: SURFACES }), field("saturation", "Saturation", "number", 0.4, { step: 0.05 })],
		inputs: [colorPin("color", "Colour", "#ffedd5")],
		apply: (theme, input, values) => {
			theme.surfaces[values.surface] = { color: rgbHex(input("color")), saturation: Number(values.saturation) };
		},
	},
	scale: {
		title: "Scale",
		color: OUTPUT,
		fields: [field("radius", "Corner radius", "number", 1, { step: 0.05 }), field("font", "Font size", "number", 1, { step: 0.05 })],
		apply: (theme, _, values) => {
			theme.radius = Number(values.radius) || 1;
			theme.font = Number(values.font) || 1;
		},
	},
};

export const themeLibrary = {
	types,
	categories: [
		{ name: "Colours", types: ["token", "pick"] },
		{ name: "Adjust", types: ["mix", "lighten", "darken", "opacity"] },
		{ name: "Theme", types: ["recolor", "recolor_raw", "gradient", "image", "tint", "surface", "scale"] },
	],
};

function literal(pin, value) {
	if (pin.kind === "color") return parseArgb(value ?? pin.control?.default) ?? WHITE;
	return Number(value ?? pin.control?.default ?? 0) || 0;
}

export function compileTheme(graph, palette, details) {
	const nodes = new Map(graph.nodes.map((node) => [node.id, node]));
	const theme = { ...details, colors: [], gradient: [], image: "", opacity: 1, tint: { color: "", saturation: 0.4, neutral: 0.3 }, radius: 1, font: 1 };
	theme.surfaces = Object.fromEntries(SURFACES.map((name) => [name, { color: "", saturation: 0 }]));

	function input(node, name, depth) {
		const link = graph.links.find((entry) => entry.to.node === node.id && entry.to.pin === name);
		const pin = types[node.type].inputs.find((entry) => entry.name === name);
		if (link && nodes.has(link.from.node) && depth < MAX_DEPTH) {
			const value = evaluate(nodes.get(link.from.node), depth + 1);
			if (pin.kind === "number") return typeof value === "number" ? value : 0;
			return typeof value === "object" ? value : WHITE;
		}
		return literal(pin, node.values[name]);
	}

	function evaluate(node, depth) {
		const spec = types[node.type];
		return spec?.evaluate?.((name) => input(node, name, depth), node.values, palette) ?? WHITE;
	}

	for (const node of [...graph.nodes].sort((left, right) => left.y - right.y || left.x - right.x)) {
		types[node.type]?.apply?.(theme, (name) => input(node, name, 0), node.values, palette);
	}
	return theme;
}

const link = (fromNode, fromPin, toNode, toPin) => ({ from: { node: fromNode, pin: fromPin }, to: { node: toNode, pin: toPin } });

export const themeBlueprints = {
	"Ember from one colour": {
		nodes: [
			{ id: 1, type: "pick", x: 20, y: 40, values: { color: "#f97316", alpha: 1 } },
			{ id: 2, type: "recolor", x: 300, y: 20, values: { token: "BRAND_500" } },
			{ id: 3, type: "lighten", x: 260, y: 200, values: { amount: 0.25 } },
			{ id: 4, type: "recolor", x: 480, y: 200, values: { token: "TEXT_LINK" } },
			{ id: 5, type: "darken", x: 260, y: 380, values: { amount: 0.82 } },
			{ id: 6, type: "darken", x: 260, y: 520, values: { amount: 0.9 } },
			{ id: 7, type: "gradient", x: 500, y: 420, values: {} },
			{ id: 8, type: "tint", x: 700, y: 40, values: { saturation: 0.42, neutral: 0.3 } },
		],
		links: [
			link(1, "color", 2, "color"),
			link(1, "color", 3, "a"),
			link(3, "color", 4, "color"),
			link(1, "color", 5, "a"),
			link(1, "color", 6, "a"),
			link(5, "color", 7, "top"),
			link(6, "color", 7, "bottom"),
			link(1, "color", 8, "color"),
		],
	},
};
