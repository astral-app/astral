import { ICON_NAMES } from "./icon-names.js";
import { element, icon } from "./nodes.js";
import { slug } from "./theme.js";
import { stringifyToml } from "./toml.js";

const SHOWN_ICONS = 120;
const PREVIEW_ROWS = ["ic_mana_settings", "ic_mana_bell", "ic_mana_lock", "ic_mana_paintbrush_thin", "ic_mana_puzzle_piece", "ic_mana_activities"];

export function emptyIconPack() {
	return { name: "My Icons", version: "0.0.1", description: "Made in the astral playground.", icons: {}, aliases: [] };
}

export function iconName(fileName) {
	return fileName.replace(/\.png$/i, "").replace(/@\dx$/, "");
}

export function iconOverrides(pack) {
	const map = new Map(Object.entries(pack.icons).map(([name, entry]) => [name, entry.url]));
	for (const alias of pack.aliases) {
		const target = pack.icons[alias.target];
		if (alias.name && target) map.set(alias.name, target.url);
	}
	return map;
}

export function iconPackManifest(pack) {
	const table = { id: slug(pack.name, "my-icons"), name: pack.name, description: pack.description, version: pack.version };
	const aliases = Object.fromEntries(pack.aliases.filter((alias) => alias.name && alias.target).map((alias) => [alias.name, alias.target]));
	if (Object.keys(aliases).length > 0) table.aliases = aliases;
	table.authors = [{ name: "you", id: "0" }];
	return stringifyToml(table);
}

export function iconPackFiles(pack) {
	const id = slug(pack.name, "my-icons");
	return [
		{ name: `${id}/manifest.toml`, text: iconPackManifest(pack) },
		...Object.entries(pack.icons).map(([name, entry]) => ({ name: `${id}/icons/${name}@3x.png`, bytes: entry.bytes })),
	];
}

async function readIcon(file) {
	const bytes = new Uint8Array(await file.arrayBuffer());
	return { url: URL.createObjectURL(new Blob([bytes], { type: "image/png" })), bytes };
}

function pickFiles(multiple) {
	return new Promise((resolve) => {
		const input = element("input");
		input.type = "file";
		input.accept = "image/png";
		input.multiple = multiple;
		input.addEventListener("change", () => resolve([...input.files]));
		input.click();
	});
}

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

export function renderIconPackBuilder(host, { pack, change }) {
	const state = { query: "", replacedOnly: false };
	const update = (mutate, rerender) => {
		mutate(pack);
		change(pack, rerender);
	};

	async function addFiles(files, forName) {
		for (const file of files) {
			const name = forName ?? iconName(file.name);
			if (!name) continue;
			const previous = pack.icons[name];
			if (previous) URL.revokeObjectURL(previous.url);
			pack.icons[name] = await readIcon(file);
		}
		change(pack, true);
	}

	const details = element("section", "builder-section");
	details.append(
		element("h3", null, "Details"),
		labelled("Name", textInput(pack.name, (value) => update((draft) => (draft.name = value)))),
		labelled("Version", textInput(pack.version, (value) => update((draft) => (draft.version = value)))),
		labelled("Description", textInput(pack.description, (value) => update((draft) => (draft.description = value)))),
	);

	const drop = element("div", "builder-drop", "Drop PNGs here, named like ic_mana_bell@3x.png, or click to choose files. Draw them at 3× for crisp icons.");
	drop.addEventListener("click", async () => addFiles(await pickFiles(true)));
	drop.addEventListener("dragover", (event) => {
		event.preventDefault();
		drop.classList.add("over");
	});
	drop.addEventListener("dragleave", () => drop.classList.remove("over"));
	drop.addEventListener("drop", (event) => {
		event.preventDefault();
		drop.classList.remove("over");
		addFiles([...event.dataTransfer.files].filter((file) => /\.png$/i.test(file.name)));
	});

	const search = element("input", "builder-input");
	search.placeholder = "Search icon names";
	const onlyReplaced = element("input");
	onlyReplaced.type = "checkbox";
	const grid = element("div", "icon-grid");
	const counter = element("p", "builder-help");

	function renderGrid() {
		const names = [...new Set([...ICON_NAMES, ...Object.keys(pack.icons)])]
			.filter((name) => name.includes(state.query))
			.filter((name) => !state.replacedOnly || pack.icons[name]);
		counter.textContent = `${Object.keys(pack.icons).length} of ${ICON_NAMES.length} icons replaced${names.length > SHOWN_ICONS ? `; showing ${SHOWN_ICONS} of ${names.length}, search to narrow` : ""}.`;
		grid.replaceChildren(
			...names.slice(0, SHOWN_ICONS).map((name) => {
				const cell = element("button", "icon-cell");
				cell.type = "button";
				cell.classList.toggle("replaced", Boolean(pack.icons[name]));
				cell.title = pack.icons[name] ? `${name}: click to replace, right-click to remove` : `${name}: click to add a PNG`;
				cell.append(pack.icons[name] ? icon(pack.icons[name].url, 28) : icon(name, 28), element("span", "icon-cell-name", name.replace(/^ic_(mana_)?/, "")));
				cell.addEventListener("click", async () => addFiles(await pickFiles(false), name));
				cell.addEventListener("contextmenu", (event) => {
					if (!pack.icons[name]) return;
					event.preventDefault();
					URL.revokeObjectURL(pack.icons[name].url);
					update((draft) => delete draft.icons[name], true);
				});
				cell.addEventListener("dragover", (event) => event.preventDefault());
				cell.addEventListener("drop", (event) => {
					event.preventDefault();
					event.stopPropagation();
					const file = [...event.dataTransfer.files].find((entry) => /\.png$/i.test(entry.name));
					if (file) addFiles([file], name);
				});
				return cell;
			}),
		);
	}
	search.addEventListener("input", () => {
		state.query = search.value.trim();
		renderGrid();
	});
	onlyReplaced.addEventListener("change", () => {
		state.replacedOnly = onlyReplaced.checked;
		renderGrid();
	});
	const icons = element("section", "builder-section");
	icons.append(element("h3", null, "Icons"), drop, search, labelled("Replaced only", onlyReplaced), counter, grid);

	const aliasRows = element("div", "builder-rows");
	pack.aliases.forEach((alias, index) => {
		const row = element("div", "builder-color-row");
		const name = textInput(alias.name, (value) => update((draft) => (draft.aliases[index].name = value.trim())), "icon to cover");
		const target = textInput(alias.target, (value) => update((draft) => (draft.aliases[index].target = value.trim())), "drawn with");
		name.setAttribute("list", "icon-name-list");
		target.setAttribute("list", "icon-name-list");
		const remove = element("button", "builder-remove", "×");
		remove.type = "button";
		remove.addEventListener("click", () => update((draft) => draft.aliases.splice(index, 1), true));
		row.append(name, element("span", "builder-arrow", "→"), target, remove);
		aliasRows.append(row);
	});
	const addAlias = element("button", "builder-add", "Add alias");
	addAlias.type = "button";
	addAlias.addEventListener("click", () => update((draft) => draft.aliases.push({ name: "", target: "" }), true));
	const list = element("datalist");
	list.id = "icon-name-list";
	for (const name of ICON_NAMES) list.append(new Option(name));
	const aliases = element("section", "builder-section");
	aliases.append(element("h3", null, "Aliases"), element("p", "builder-help", "Draw an icon you didn't replace with one you did."), aliasRows, addAlias, list);

	host.replaceChildren(details, icons, aliases);
	renderGrid();
}

export function iconPreviewScreen(pack) {
	const screen = element("div", "screen icon-preview");
	const title = element("div", "screen-header");
	title.append(element("span", "screen-title", pack.name || "Icons"));
	const rows = element("div", "settings-group");
	for (const name of PREVIEW_ROWS) {
		const row = element("div", "settings-row");
		row.append(icon(name, 22), element("span", "settings-row-title", name.replace(/^ic_mana_/, "").replace(/_/g, " ")));
		rows.append(row);
	}
	const replaced = Object.keys(pack.icons);
	const grid = element("div", "icon-preview-grid");
	for (const name of replaced) grid.append(icon(name, 30));
	screen.append(title, rows, element("div", "icon-preview-caption", replaced.length > 0 ? "Your icons" : "Add PNGs on the left to see them here and across the screens."), grid);
	return screen;
}
