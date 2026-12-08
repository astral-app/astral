import { element } from "./nodes.js";

export function createExamplesMenu(host, { onPick }) {
	const button = element("button", "examples-button");
	button.type = "button";
	button.setAttribute("aria-haspopup", "menu");
	button.setAttribute("aria-expanded", "false");
	const label = element("span", "examples-label", "Examples");
	const chevron = element("span", "examples-chevron", "▾");
	button.append(label, chevron);
	const list = element("div", "examples-list");
	list.setAttribute("role", "menu");
	list.hidden = true;
	host.replaceChildren(button, list);

	function close() {
		list.hidden = true;
		button.setAttribute("aria-expanded", "false");
	}

	function open() {
		list.hidden = false;
		button.setAttribute("aria-expanded", "true");
		list.querySelector("button")?.focus();
	}

	function item(entry) {
		const row = element("button", "examples-item");
		row.type = "button";
		row.setAttribute("role", "menuitem");
		const head = element("span", "examples-item-head");
		head.append(element("span", "examples-item-name", entry.name));
		for (const kind of entry.kinds ?? []) head.append(element("span", "examples-kind", kind));
		row.append(head);
		if (entry.description) row.append(element("span", "examples-item-description", entry.description));
		row.addEventListener("click", () => {
			close();
			onPick(entry);
		});
		return row;
	}

	function setEntries({ title, heading, entries }) {
		label.textContent = title;
		host.hidden = entries.length === 0;
		list.replaceChildren(element("div", "examples-heading", heading), ...entries.map(item));
	}

	button.addEventListener("click", () => (list.hidden ? open() : close()));
	document.addEventListener("click", (event) => {
		if (!host.contains(event.target)) close();
	});
	list.addEventListener("keydown", (event) => {
		const items = [...list.querySelectorAll(".examples-item")];
		const index = items.indexOf(document.activeElement);
		if (event.key === "Escape") {
			close();
			button.focus();
		} else if (event.key === "ArrowDown") {
			event.preventDefault();
			items[(index + 1) % items.length]?.focus();
		} else if (event.key === "ArrowUp") {
			event.preventDefault();
			items[(index - 1 + items.length) % items.length]?.focus();
		}
	});

	return { setEntries };
}
