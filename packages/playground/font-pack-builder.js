import { element } from "./nodes.js";
import { slug } from "./theme.js";
import { stringifyToml } from "./toml.js";

export const FONT_FACES = [
	["normal", "Regular", 400],
	["medium", "Medium", 500],
	["semibold", "Semibold", 600],
	["bold", "Bold", 700],
	["extrabold", "Extra bold", 800],
];

const SYSTEM_FONTS = [
	"AvenirNext-Regular",
	"AvenirNext-Medium",
	"AvenirNext-DemiBold",
	"AvenirNext-Bold",
	"AvenirNext-Heavy",
	"HelveticaNeue",
	"HelveticaNeue-Medium",
	"HelveticaNeue-Bold",
	"Futura-Medium",
	"Futura-Bold",
	"Georgia",
	"Georgia-Bold",
	"Menlo-Regular",
	"Menlo-Bold",
	"Optima-Regular",
	"Optima-Bold",
	"GillSans",
	"GillSans-SemiBold",
	"GillSans-Bold",
	"Rockwell-Regular",
	"Rockwell-Bold",
	"Didot",
	"Didot-Bold",
	"ChalkboardSE-Regular",
	"ChalkboardSE-Bold",
	"AmericanTypewriter",
	"AmericanTypewriter-Bold",
];

const PREVIEW_FAMILY = "astral-font-pack";
const STYLE_ID = "font-pack-preview";

export function emptyFontPack() {
	return {
		name: "My Font",
		version: "0.0.1",
		description: "Made in the astral playground.",
		faces: Object.fromEntries(FONT_FACES.map(([face]) => [face, { name: "", file: null }])),
	};
}

function faceValue(face) {
	return face.file ? face.file.name : face.name;
}

export function fontPackManifest(pack) {
	const faces = Object.fromEntries(FONT_FACES.map(([face]) => [face, faceValue(pack.faces[face])]).filter(([, value]) => value));
	return stringifyToml({
		id: slug(pack.name, "my-font"),
		name: pack.name,
		description: pack.description,
		version: pack.version,
		faces,
		authors: [{ name: "you", id: "0" }],
	});
}

export function fontPackFiles(pack) {
	const id = slug(pack.name, "my-font");
	const files = FONT_FACES.map(([face]) => pack.faces[face].file).filter(Boolean);
	const unique = [...new Map(files.map((file) => [file.name, file])).values()];
	return [{ name: `${id}/manifest.toml`, text: fontPackManifest(pack) }, ...unique.map((file) => ({ name: `${id}/fonts/${file.name}`, bytes: file.bytes }))];
}

function source(face) {
	if (face.file) return `url(${JSON.stringify(face.file.url)})`;
	if (face.name) return `local(${JSON.stringify(face.name)})`;
	return undefined;
}

export function applyFontPreview(phone, pack) {
	clearFontPreview(phone);
	if (!pack) return;
	const rules = FONT_FACES.map(([face, , weight]) => {
		const src = source(pack.faces[face]);
		return src ? `@font-face { font-family: "${PREVIEW_FAMILY}"; font-weight: ${weight}; src: ${src}; }` : "";
	}).filter(Boolean);
	if (rules.length === 0) return;
	const style = element("style");
	style.id = STYLE_ID;
	style.textContent = rules.join("\n");
	document.head.append(style);
	phone.style.setProperty("--pack-font", `"${PREVIEW_FAMILY}"`);
	phone.classList.add("font-packed");
}

export function clearFontPreview(phone) {
	document.getElementById(STYLE_ID)?.remove();
	phone.style.removeProperty("--pack-font");
	phone.classList.remove("font-packed");
}

function pickFont() {
	return new Promise((resolve) => {
		const input = element("input");
		input.type = "file";
		input.accept = ".ttf,.otf,font/ttf,font/otf";
		input.addEventListener("change", () => resolve(input.files[0]));
		input.click();
	});
}

function textInput(value, change, placeholder, list) {
	const input = element("input", "builder-input");
	input.value = value ?? "";
	if (placeholder) input.placeholder = placeholder;
	if (list) input.setAttribute("list", list);
	input.addEventListener("input", () => change(input.value));
	return input;
}

function labelled(text, control) {
	const label = element("label", "builder-field");
	label.append(element("span", "builder-label", text), control);
	return label;
}

export function renderFontPackBuilder(host, { pack, change }) {
	const update = (mutate, rerender) => {
		mutate(pack);
		change(pack, rerender);
	};
	const datalist = element("datalist");
	datalist.id = "system-font-list";
	for (const name of SYSTEM_FONTS) datalist.append(new Option(name));

	const details = element("section", "builder-section");
	details.append(
		element("h3", null, "Details"),
		labelled("Name", textInput(pack.name, (value) => update((draft) => (draft.name = value)))),
		labelled("Version", textInput(pack.version, (value) => update((draft) => (draft.version = value)))),
		labelled("Description", textInput(pack.description, (value) => update((draft) => (draft.description = value)))),
	);

	const faces = element("section", "builder-section");
	faces.append(
		element("h3", null, "Faces"),
		element("p", "builder-help", "Give each weight a font installed on iOS by its PostScript name, or upload a .ttf or .otf to ship it in the pack. Weights you leave empty stay Discord's."),
	);
	for (const [face, label, weight] of FONT_FACES) {
		const current = pack.faces[face];
		const row = element("div", "font-face-row");
		const sample = element("span", "font-sample", "The quick brown fox");
		sample.style.fontFamily = `"${PREVIEW_FAMILY}", system-ui, sans-serif`;
		sample.style.fontWeight = String(weight);
		const name = textInput(current.file ? current.file.name : current.name, (value) => update((draft) => (draft.faces[face] = { name: value.trim(), file: null })), "PostScript name", datalist.id);
		name.disabled = Boolean(current.file);
		const upload = element("button", "builder-add", current.file ? "Remove file" : "Upload");
		upload.type = "button";
		upload.addEventListener("click", async () => {
			if (current.file) {
				URL.revokeObjectURL(current.file.url);
				update((draft) => (draft.faces[face] = { name: "", file: null }), true);
				return;
			}
			const file = await pickFont();
			if (!file) return;
			const bytes = new Uint8Array(await file.arrayBuffer());
			const url = URL.createObjectURL(new Blob([bytes]));
			update((draft) => (draft.faces[face] = { name: "", file: { name: file.name.replace(/[^\w.-]/g, "_"), bytes, url } }), true);
		});
		const top = element("div", "font-face-top");
		top.append(element("span", "builder-label", `${label} (${weight})`), name, upload);
		row.append(top, sample);
		faces.append(row);
	}
	host.replaceChildren(datalist, details, faces);
}
