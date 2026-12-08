import { element } from "./nodes.js";

const MIN_ZOOM = 0.4;
const MAX_ZOOM = 1.6;
const ZOOM_STEP = 0.0015;
const WIRE_BEND = 0.5;
const MIN_BEND = 40;
const SPAWN_SPREAD = 24;

export const PIN_COLORS = {
	exec: "#f2f3f5",
	text: "#f472b6",
	number: "#4ade80",
	boolean: "#f87171",
	color: "#facc15",
	any: "#a3a6aa",
};

function compatible(from, to) {
	if (from === "exec" || to === "exec") return from === to;
	return from === to || from === "any" || to === "any" || to === "text";
}

function controlInput(control, value, change, datalist) {
	if (control.type === "boolean") {
		const box = element("input", "graph-control");
		box.type = "checkbox";
		box.checked = Boolean(value);
		box.addEventListener("change", () => change(box.checked));
		return box;
	}
	if (control.type === "select") {
		const select = element("select", "graph-control");
		for (const option of control.options) select.append(new Option(option.label ?? option, option.value ?? option));
		select.value = value ?? control.options[0]?.value ?? control.options[0];
		select.addEventListener("change", () => change(select.value));
		return select;
	}
	const input = element("input", "graph-control");
	input.type = control.type === "color" ? "color" : control.type === "number" ? "number" : "text";
	if (control.type === "number" && control.step) input.step = String(control.step);
	if (control.list) input.setAttribute("list", datalist(control.list));
	input.value = value ?? "";
	if (control.placeholder) input.placeholder = control.placeholder;
	input.addEventListener("input", () => change(control.type === "number" ? Number(input.value) : input.value));
	return input;
}

export function createGraph(host, { library, onChange, lists = {} }) {
	let state = { nodes: [], links: [] };
	let view = { x: 40, y: 40, zoom: 1 };
	let selected = null;
	let nextId = 1;
	let dragWire = null;

	const shell = element("div", "graph-shell");
	const palette = element("aside", "graph-palette");
	const search = element("input", "graph-search");
	search.placeholder = "Search nodes";
	const paletteList = element("div", "graph-palette-list");
	palette.append(search, paletteList);
	const canvas = element("div", "graph-canvas");
	const world = element("div", "graph-world");
	const wires = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	wires.classList.add("graph-wires");
	const hint = element("div", "graph-hint", "Drag from a pin to wire it. Drag the background to pan, scroll to zoom. Select a node and press Delete to remove it.");
	world.append(wires);
	canvas.append(world, hint);
	shell.append(palette, canvas);
	host.replaceChildren(shell);

	const datalists = new Map();
	function datalist(name) {
		if (datalists.has(name)) return datalists.get(name);
		const id = `graph-list-${name}`;
		const list = element("datalist");
		list.id = id;
		for (const value of lists[name] ?? []) list.append(new Option(value));
		shell.append(list);
		datalists.set(name, id);
		return id;
	}

	function emit() {
		onChange?.(snapshot());
	}

	function snapshot() {
		return JSON.parse(JSON.stringify(state));
	}

	function spec(node) {
		return library.types[node.type];
	}

	function applyView() {
		world.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.zoom})`;
	}

	function pinElement(nodeId, side, pin) {
		return world.querySelector(`.pin-dot[data-node="${nodeId}"][data-side="${side}"][data-pin="${pin}"]`);
	}

	function pinPoint(dot) {
		const box = dot.getBoundingClientRect();
		const origin = world.getBoundingClientRect();
		return { x: (box.left + box.width / 2 - origin.left) / view.zoom, y: (box.top + box.height / 2 - origin.top) / view.zoom };
	}

	function curve(from, to) {
		const bend = Math.max(MIN_BEND, Math.abs(to.x - from.x) * WIRE_BEND);
		return `M ${from.x} ${from.y} C ${from.x + bend} ${from.y}, ${to.x - bend} ${to.y}, ${to.x} ${to.y}`;
	}

	function wirePath(d, kind, dashed) {
		const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
		path.setAttribute("d", d);
		path.setAttribute("stroke", PIN_COLORS[kind] ?? PIN_COLORS.any);
		path.setAttribute("class", dashed ? "graph-wire graph-wire-pending" : "graph-wire");
		return path;
	}

	function drawWires() {
		wires.replaceChildren();
		for (const link of state.links) {
			const from = pinElement(link.from.node, "out", link.from.pin);
			const to = pinElement(link.to.node, "in", link.to.pin);
			if (!from || !to) continue;
			wires.append(wirePath(curve(pinPoint(from), pinPoint(to)), from.dataset.kind));
		}
		if (dragWire) {
			const start = pinPoint(dragWire.dot);
			const points = dragWire.side === "out" ? [start, dragWire.point] : [dragWire.point, start];
			wires.append(wirePath(curve(...points), dragWire.kind, true));
		}
	}

	function linked(nodeId, side, pin) {
		return state.links.some((link) => (side === "in" ? link.to : link.from).node === nodeId && (side === "in" ? link.to : link.from).pin === pin);
	}

	function pinRow(node, pin, side) {
		const row = element("div", `graph-pin graph-pin-${side}`);
		const dot = element("span", `pin-dot pin-${pin.kind}`);
		Object.assign(dot.dataset, { node: node.id, side, pin: pin.name, kind: pin.kind });
		dot.style.setProperty("--pin", PIN_COLORS[pin.kind] ?? PIN_COLORS.any);
		dot.classList.toggle("connected", linked(node.id, side, pin.name));
		const label = element("span", "graph-pin-label", pin.label ?? "");
		if (side === "out") row.append(label, dot);
		else row.append(dot, label);
		if (side === "in" && pin.control && !linked(node.id, "in", pin.name)) {
			row.append(
				controlInput(pin.control, node.values[pin.name] ?? pin.control.default, (value) => {
					node.values[pin.name] = value;
					emit();
				}, datalist),
			);
		}
		return row;
	}

	function nodeElement(node) {
		const description = spec(node);
		const box = element("div", "graph-node");
		box.dataset.id = node.id;
		box.classList.toggle("selected", selected === node.id);
		box.style.left = `${node.x}px`;
		box.style.top = `${node.y}px`;
		const title = element("div", "graph-node-title");
		title.style.setProperty("--node", description.color ?? "#5865f2");
		const remove = element("button", "graph-node-remove", "×");
		remove.type = "button";
		remove.title = "Remove node";
		remove.addEventListener("click", (event) => {
			event.stopPropagation();
			removeNode(node.id);
		});
		title.append(element("span", null, description.title), remove);
		box.append(title);
		const fields = element("div", "graph-fields");
		for (const field of description.fields ?? []) {
			const row = element("label", "graph-field");
			row.append(
				element("span", null, field.label),
				controlInput(field.control, node.values[field.name] ?? field.control.default, (value) => {
					node.values[field.name] = value;
					emit();
				}, datalist),
			);
			fields.append(row);
		}
		if (fields.childElementCount > 0) box.append(fields);
		const pins = element("div", "graph-pins");
		const inputs = element("div", "graph-pins-in");
		const outputs = element("div", "graph-pins-out");
		for (const pin of description.inputs ?? []) inputs.append(pinRow(node, pin, "in"));
		for (const pin of description.outputs ?? []) outputs.append(pinRow(node, pin, "out"));
		pins.append(inputs, outputs);
		box.append(pins);
		title.addEventListener("pointerdown", (event) => startNodeDrag(event, node, box));
		box.addEventListener("pointerdown", () => select(node.id));
		return box;
	}

	function render() {
		for (const box of world.querySelectorAll(".graph-node")) box.remove();
		for (const node of state.nodes) {
			if (spec(node)) world.append(nodeElement(node));
		}
		requestAnimationFrame(drawWires);
	}

	function select(id) {
		selected = id;
		for (const box of world.querySelectorAll(".graph-node")) box.classList.toggle("selected", box.dataset.id === String(id));
	}

	function removeNode(id) {
		state.nodes = state.nodes.filter((node) => node.id !== id);
		state.links = state.links.filter((link) => link.from.node !== id && link.to.node !== id);
		if (selected === id) selected = null;
		render();
		emit();
	}

	function defaults(description) {
		const values = {};
		for (const field of description.fields ?? []) values[field.name] = field.control.default;
		for (const pin of description.inputs ?? []) if (pin.control) values[pin.name] = pin.control.default;
		return values;
	}

	function addNode(type, position) {
		const description = library.types[type];
		if (!description) return;
		const box = canvas.getBoundingClientRect();
		const spread = (state.nodes.length % 5) * SPAWN_SPREAD;
		const point = position ?? { x: (box.width / 2 - view.x) / view.zoom - 90 + spread, y: (box.height / 3 - view.y) / view.zoom + spread };
		const node = { id: nextId++, type, x: Math.round(point.x), y: Math.round(point.y), values: defaults(description) };
		state.nodes.push(node);
		select(node.id);
		render();
		emit();
	}

	function startNodeDrag(event, node, box) {
		if (event.target.closest("button")) return;
		event.preventDefault();
		event.stopPropagation();
		select(node.id);
		const start = { x: event.clientX, y: event.clientY, nodeX: node.x, nodeY: node.y };
		const move = (moved) => {
			node.x = Math.round(start.nodeX + (moved.clientX - start.x) / view.zoom);
			node.y = Math.round(start.nodeY + (moved.clientY - start.y) / view.zoom);
			box.style.left = `${node.x}px`;
			box.style.top = `${node.y}px`;
			drawWires();
		};
		const up = () => {
			window.removeEventListener("pointermove", move);
			window.removeEventListener("pointerup", up);
			emit();
		};
		window.addEventListener("pointermove", move);
		window.addEventListener("pointerup", up);
	}

	function worldPoint(event) {
		const origin = world.getBoundingClientRect();
		return { x: (event.clientX - origin.left) / view.zoom, y: (event.clientY - origin.top) / view.zoom };
	}

	function connect(output, input) {
		const kind = (dot) => dot.dataset.kind;
		if (!compatible(kind(output), kind(input)) || output.dataset.node === input.dataset.node) return;
		const from = { node: Number(output.dataset.node), pin: output.dataset.pin };
		const to = { node: Number(input.dataset.node), pin: input.dataset.pin };
		const execOut = kind(output) === "exec";
		state.links = state.links.filter((link) => {
			if (execOut) return !(link.from.node === from.node && link.from.pin === from.pin);
			return !(link.to.node === to.node && link.to.pin === to.pin);
		});
		state.links.push({ from, to });
	}

	function startWire(event, dot) {
		event.preventDefault();
		event.stopPropagation();
		let origin = dot;
		if (dot.dataset.side === "in" && dot.dataset.kind !== "exec" && dot.classList.contains("connected")) {
			const id = Number(dot.dataset.node);
			const existing = state.links.find((link) => link.to.node === id && link.to.pin === dot.dataset.pin);
			if (existing) {
				state.links = state.links.filter((link) => link !== existing);
				origin = pinElement(existing.from.node, "out", existing.from.pin) ?? dot;
				render();
				origin = pinElement(existing.from.node, "out", existing.from.pin) ?? dot;
			}
		}
		dragWire = { dot: origin, side: origin.dataset.side, kind: origin.dataset.kind, point: worldPoint(event) };
		const move = (moved) => {
			dragWire.point = worldPoint(moved);
			drawWires();
		};
		const up = (released) => {
			window.removeEventListener("pointermove", move);
			window.removeEventListener("pointerup", up);
			const target = document.elementFromPoint(released.clientX, released.clientY)?.closest(".pin-dot");
			const source = dragWire.dot;
			dragWire = null;
			if (target && target.dataset.side !== source.dataset.side) {
				const [output, input] = source.dataset.side === "out" ? [source, target] : [target, source];
				connect(output, input);
			}
			render();
			emit();
		};
		window.addEventListener("pointermove", move);
		window.addEventListener("pointerup", up);
	}

	world.addEventListener("pointerdown", (event) => {
		const dot = event.target.closest(".pin-dot");
		if (dot) startWire(event, dot);
	});

	canvas.addEventListener("pointerdown", (event) => {
		if (event.target !== canvas && event.target !== world && event.target !== wires) return;
		select(null);
		const start = { x: event.clientX, y: event.clientY, viewX: view.x, viewY: view.y };
		canvas.classList.add("panning");
		const move = (moved) => {
			view.x = start.viewX + moved.clientX - start.x;
			view.y = start.viewY + moved.clientY - start.y;
			applyView();
		};
		const up = () => {
			canvas.classList.remove("panning");
			window.removeEventListener("pointermove", move);
			window.removeEventListener("pointerup", up);
		};
		window.addEventListener("pointermove", move);
		window.addEventListener("pointerup", up);
	});

	canvas.addEventListener(
		"wheel",
		(event) => {
			event.preventDefault();
			const box = canvas.getBoundingClientRect();
			const cursor = { x: event.clientX - box.left, y: event.clientY - box.top };
			const zoom = Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, view.zoom * (1 - event.deltaY * ZOOM_STEP)));
			view.x = cursor.x - ((cursor.x - view.x) * zoom) / view.zoom;
			view.y = cursor.y - ((cursor.y - view.y) * zoom) / view.zoom;
			view.zoom = zoom;
			applyView();
		},
		{ passive: false },
	);

	shell.tabIndex = 0;
	shell.addEventListener("keydown", (event) => {
		if (!["Delete", "Backspace"].includes(event.key) || selected === null) return;
		if (event.target.closest("input, select, textarea")) return;
		event.preventDefault();
		removeNode(selected);
	});

	function renderPalette() {
		const query = search.value.trim().toLowerCase();
		paletteList.replaceChildren();
		for (const category of library.categories) {
			const types = category.types.filter((type) => library.types[type].title.toLowerCase().includes(query));
			if (types.length === 0) continue;
			paletteList.append(element("div", "graph-category", category.name));
			for (const type of types) {
				const button = element("button", "graph-palette-item", library.types[type].title);
				button.type = "button";
				button.style.setProperty("--node", library.types[type].color ?? "#5865f2");
				button.title = library.types[type].description ?? "";
				button.addEventListener("click", () => addNode(type));
				paletteList.append(button);
			}
		}
	}

	search.addEventListener("input", renderPalette);
	renderPalette();
	applyView();

	return {
		load(next) {
			state = JSON.parse(JSON.stringify(next ?? { nodes: [], links: [] }));
			nextId = Math.max(0, ...state.nodes.map((node) => node.id)) + 1;
			selected = null;
			render();
		},
		state: snapshot,
		redraw: () => requestAnimationFrame(drawWires),
	};
}
