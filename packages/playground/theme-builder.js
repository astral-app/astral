import { argbHex, cssColor, parseArgb, rgbHex, tokenNamed } from "./colors.js";
import { element } from "./nodes.js";
import { SURFACES } from "./theme.js";

const QUICK_TOKENS = ["BRAND_500", "TEXT_DEFAULT", "TEXT_STRONG", "TEXT_MUTED", "TEXT_LINK", "BACKGROUND_BASE_LOWER", "BACKGROUND_BASE_LOW", "BACKGROUND_SURFACE_HIGH", "STATUS_POSITIVE", "STATUS_DANGER", "MENTION_BACKGROUND"];

function labelled(text, control) {
	const label = element("label", "builder-field");
	label.append(element("span", "builder-label", text), control);
	return label;
}

function textInput(value, change, placeholder) {
	const input = element("input", "builder-input");
	input.value = value ?? "";
	if (placeholder) input.placeholder = placeholder;
	input.addEventListener("input", () => change(input.value));
	return input;
}

function numberInput(value, change, { min = 0, max = 1, step = 0.05 } = {}) {
	const wrap = element("span", "builder-range");
	const range = element("input");
	range.type = "range";
	Object.assign(range, { min: String(min), max: String(max), step: String(step), value: String(value) });
	const readout = element("span", "builder-readout", Number(value).toFixed(2));
	range.addEventListener("input", () => {
		readout.textContent = Number(range.value).toFixed(2);
		change(Number(range.value));
	});
	wrap.append(range, readout);
	return wrap;
}

function colorInput(value, change) {
	const input = element("input", "builder-color");
	input.type = "color";
	input.value = parseArgb(value) ? rgbHex(parseArgb(value)) : "#5865f2";
	input.addEventListener("input", () => change(input.value));
	return input;
}

function swatch(argb) {
	const color = parseArgb(argb);
	const node = element("span", "builder-swatch");
	if (color) node.style.background = cssColor(color);
	node.title = argb ?? "";
	return node;
}

function section(title, ...children) {
	const node = element("section", "builder-section");
	node.append(element("h3", null, title), ...children);
	return node;
}

function tokenName(palette, argb) {
	const upper = String(argb).toUpperCase();
	for (const name of QUICK_TOKENS) if (tokenNamed(palette, name) === upper) return name;
	return Object.entries(palette.tokens).find(([, value]) => value === upper)?.[0] ?? Object.entries(palette.raw).find(([, value]) => value === upper)?.[0];
}

export function renderThemeForm(host, { theme, palette, change }) {
	const update = (mutate, rerender = false) => {
		mutate(theme);
		change(theme, rerender);
	};
	const datalist = element("datalist");
	datalist.id = "theme-token-list";
	for (const name of [...Object.keys(palette.tokens), ...Object.keys(palette.raw)]) datalist.append(new Option(name));

	const details = section(
		"Details",
		labelled("Name", textInput(theme.name, (value) => update((draft) => (draft.name = value)))),
		labelled("Version", textInput(theme.version, (value) => update((draft) => (draft.version = value)))),
		labelled("Description", textInput(theme.description, (value) => update((draft) => (draft.description = value)))),
	);

	const rows = element("div", "builder-rows");
	theme.colors.forEach((entry, index) => {
		const row = element("div", "builder-color-row");
		const from = textInput(tokenName(palette, entry.from) ?? entry.from, (value) => {
			const resolved = tokenNamed(palette, value.trim()) ?? (parseArgb(value) ? value.trim().toUpperCase() : undefined);
			if (!resolved) return;
			update((draft) => (draft.colors[index].from = resolved));
			original.replaceWith((original = swatch(resolved)));
		}, "Token or AARRGGBB");
		from.setAttribute("list", datalist.id);
		let original = swatch(entry.from);
		const target = parseArgb(entry.to);
		const alpha = numberInput((target?.a ?? 255) / 255, (value) => update((draft) => (draft.colors[index].to = argbHex({ ...(parseArgb(draft.colors[index].to) ?? target), a: value * 255 }))));
		const picker = colorInput(entry.to, (value) => update((draft) => (draft.colors[index].to = argbHex({ ...parseArgb(value), a: parseArgb(draft.colors[index].to)?.a ?? 255 }))));
		const remove = element("button", "builder-remove", "×");
		remove.type = "button";
		remove.title = "Remove";
		remove.addEventListener("click", () => update((draft) => draft.colors.splice(index, 1), true));
		row.append(original, from, element("span", "builder-arrow", "→"), picker, alpha, remove);
		rows.append(row);
	});
	const add = element("button", "builder-add", "Add colour");
	add.type = "button";
	add.addEventListener("click", () => update((draft) => draft.colors.push({ from: tokenNamed(palette, "BRAND_500"), to: "FFF97316" }), true));
	const quick = element("div", "builder-chips");
	for (const name of QUICK_TOKENS) {
		const chip = element("button", "builder-chip");
		chip.type = "button";
		chip.append(swatch(tokenNamed(palette, name)), document.createTextNode(name.toLowerCase().replace(/_/g, " ")));
		chip.addEventListener("click", () => {
			const from = tokenNamed(palette, name);
			if (theme.colors.some((entry) => entry.from === from)) return;
			update((draft) => draft.colors.push({ from, to: from }), true);
		});
		quick.append(chip);
	}
	const colors = section("Colours", element("p", "builder-help", "Pick a Discord token, then the colour it should become. Every view Discord draws with that colour changes."), rows, add, quick);

	const stops = element("div", "builder-rows");
	theme.gradient.forEach((stop, index) => {
		const row = element("div", "builder-color-row");
		const remove = element("button", "builder-remove", "×");
		remove.type = "button";
		remove.addEventListener("click", () => update((draft) => draft.gradient.splice(index, 1), true));
		row.append(colorInput(stop, (value) => update((draft) => (draft.gradient[index] = value.toUpperCase()))), element("span", "builder-label", `Stop ${index + 1}`), remove);
		stops.append(row);
	});
	const addStop = element("button", "builder-add", "Add gradient stop");
	addStop.type = "button";
	addStop.addEventListener("click", () => update((draft) => draft.gradient.push(draft.gradient.at(-1) ?? "#1A0C08"), true));
	const background = section(
		"Background",
		stops,
		addStop,
		labelled("Image URL", textInput(theme.image, (value) => update((draft) => (draft.image = value.trim())), "https://…")),
		labelled("Image opacity", numberInput(theme.opacity, (value) => update((draft) => (draft.opacity = value)))),
	);

	const tintOn = element("input");
	tintOn.type = "checkbox";
	tintOn.checked = Boolean(theme.tint.color);
	tintOn.addEventListener("change", () => update((draft) => (draft.tint.color = tintOn.checked ? "#F97316" : ""), true));
	const tint = section("Tint", labelled("Tint Discord's greys", tintOn));
	if (theme.tint.color) {
		tint.append(
			labelled("Colour", colorInput(theme.tint.color, (value) => update((draft) => (draft.tint.color = value.toUpperCase())))),
			labelled("Saturation", numberInput(theme.tint.saturation, (value) => update((draft) => (draft.tint.saturation = value)))),
			labelled("Neutral", numberInput(theme.tint.neutral, (value) => update((draft) => (draft.tint.neutral = value)))),
		);
		for (const name of SURFACES) {
			const surface = theme.surfaces[name];
			const on = element("input");
			on.type = "checkbox";
			on.checked = Boolean(surface.color);
			on.addEventListener("change", () => update((draft) => (draft.surfaces[name] = { color: on.checked ? "#FFEDD5" : "", saturation: 0.4 }), true));
			const row = element("div", "builder-surface");
			row.append(labelled(`Own tint for ${name}`, on));
			if (surface.color) {
				row.append(
					colorInput(surface.color, (value) => update((draft) => (draft.surfaces[name].color = value.toUpperCase()))),
					numberInput(surface.saturation, (value) => update((draft) => (draft.surfaces[name].saturation = value))),
				);
			}
			tint.append(row);
		}
	}

	const scales = section(
		"Scale",
		labelled("Corner radius", numberInput(theme.radius, (value) => update((draft) => (draft.radius = value)), { min: 0, max: 2, step: 0.05 })),
		labelled("Font size", numberInput(theme.font, (value) => update((draft) => (draft.font = value)), { min: 0.8, max: 1.4, step: 0.05 })),
	);

	host.replaceChildren(datalist, details, colors, background, tint, scales);
}
