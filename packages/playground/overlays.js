import { avatar, css, element, icon, list, markdown } from "./nodes.js";

function buttonNode(button, act) {
	const style = button.style ?? "secondary";
	const node = element("button", `sheet-button ${style}`, button.label ?? button.title ?? button.content ?? "");
	node.type = "button";
	node.addEventListener("click", () => act(button.action ?? button.label ?? "", button.value));
	return node;
}

function inputNode(item, act) {
	const wrap = element("label", "sheet-input");
	if (item.label) wrap.append(element("span", "sheet-input-label", item.label));
	const input = element(item.multiline ? "textarea" : "input");
	input.placeholder = item.placeholder ?? "";
	input.value = item.value ?? "";
	input.addEventListener("keydown", (event) => {
		if (event.key === "Enter" && !event.shiftKey) {
			event.preventDefault();
			act(item.action ?? "input", input.value);
		}
	});
	input.addEventListener("change", () => act(item.action ?? "input", input.value));
	wrap.append(input);
	return wrap;
}

function textItem(item, className, world) {
	const node = className === "sheet-text" ? markdown(item.text ?? "", world) : element("div", null, item.text ?? "");
	node.classList.add(className);
	if (item.color) node.dataset.color = item.color;
	if (item.color && !["primary", "muted", "link", "positive", "danger"].includes(item.color)) node.style.color = css(item.color);
	if (item.align) node.style.textAlign = item.align;
	return node;
}

function messageItem(item, world) {
	const message = item.message ?? item;
	const author = message.author ?? world?.users?.[world.me];
	const node = element("div", "sheet-message");
	const body = element("div");
	body.append(element("div", "author", author?.global_name ?? author?.username ?? ""), markdown(message.content ?? item.text ?? "", world));
	node.append(avatar(author, 32), body);
	return node;
}

export function sheetItem(item, act, world) {
	if (!item || typeof item !== "object") return element("div", "sheet-text", String(item ?? ""));
	switch (item.type) {
		case "heading":
			return textItem(item, "sheet-heading", world);
		case "text":
			return textItem(item, "sheet-text", world);
		case "code":
			return element("pre", "sheet-code", item.text ?? "");
		case "message":
			return messageItem(item, world);
		case "divider":
			return element("hr", "sheet-divider");
		case "spacer": {
			const spacer = element("div");
			spacer.style.height = `${item.size ?? 8}px`;
			return spacer;
		}
		case "image":
		case "video": {
			const image = element("img", "sheet-image");
			image.src = item.url ?? item.uri ?? "";
			image.alt = item.label ?? "";
			if (item.height) image.style.height = `${item.height}px`;
			return image;
		}
		case "icon":
			return icon(item.icon ?? item.name, item.size ?? 24, item.color);
		case "attachment":
			return element("div", "sheet-attachment", item.name ?? item.filename ?? "attachment");
		case "web":
			return element("div", "sheet-web", `Web view: ${item.source ?? item.url ?? ""}`);
		case "input":
			return inputNode(item, act);
		case "button":
			return buttonNode(item, act);
		case "buttons": {
			const row = element("div", item.direction === "row" ? "sheet-row" : "sheet-buttons");
			for (const button of list(item.buttons)) row.append(buttonNode(button, act));
			return row;
		}
		case "row":
		case "column": {
			const group = element("div", item.type === "row" ? "sheet-row" : "sheet-column");
			for (const child of list(item.items ?? item.children)) group.append(sheetItem(child, act, world));
			return group;
		}
		default:
			return element("div", "sheet-unknown", `${item.type ?? "item"}`);
	}
}

export function sheet(entry, { act, dismiss, world }) {
	const spec = entry.spec ?? {};
	const backdrop = element("div", "backdrop");
	const panel = element("div", `sheet${spec.expanded ? " expanded" : ""}${spec.compact ? " compact" : ""}`);
	if (spec.grabber !== false) panel.append(element("div", "grabber"));
	if (spec.title) panel.append(element("div", "sheet-title", spec.title));
	for (const key of ["header", "items", "footer"]) {
		const area = element("div", `sheet-${key}`);
		for (const item of list(spec[key])) area.append(sheetItem(item, act, world));
		if (area.childElementCount > 0) panel.append(area);
	}
	backdrop.addEventListener("click", (event) => {
		if (event.target === backdrop && spec.dismissable !== false) dismiss();
	});
	backdrop.append(panel);
	return backdrop;
}

const TONE_ICONS = { success: "✓", info: "i", warning: "!", error: "×" };

export function toast(entry, { press, close }) {
	const node = element("div", `toast tone-${entry.tone ?? "plain"}`);
	const mark = element("div", "toast-icon", TONE_ICONS[entry.tone] ?? "★");
	const text = element("div", "toast-text");
	text.append(element("div", "toast-title", entry.title ?? ""));
	if (entry.content) text.append(element("div", "toast-content", entry.content));
	node.append(mark, text);
	const buttons = list(entry.buttons);
	if (buttons.length > 0) {
		const row = element("div", "toast-buttons");
		buttons.forEach((button, index) => {
			const control = element("button", `toast-button ${button.variant ?? "secondary"}`, button.content ?? "");
			control.type = "button";
			control.addEventListener("click", () => press(index + 1));
			row.append(control);
		});
		node.append(row);
	}
	if (typeof entry.progress === "number") {
		const bar = element("div", "toast-progress");
		bar.style.setProperty("--progress", String(Math.max(0, Math.min(1, entry.progress))));
		node.append(bar);
	}
	node.addEventListener("click", (event) => {
		if (!event.target.closest("button")) close();
	});
	return node;
}

export function alert(entry, answer) {
	const backdrop = element("div", "backdrop center");
	const box = element("div", "alert");
	box.append(element("div", "alert-title", entry.title ?? ""));
	if (entry.message) box.append(element("div", "alert-message", entry.message));
	const row = element("div", "alert-buttons");
	list(entry.buttons).forEach((label, index, all) => {
		const confirmed = index === all.length - 1 && all.length > 1;
		const control = element("button", `alert-button${confirmed && entry.danger ? " danger" : ""}`, label);
		control.type = "button";
		control.addEventListener("click", () => answer(confirmed));
		row.append(control);
	});
	box.append(row);
	backdrop.append(box);
	return backdrop;
}
