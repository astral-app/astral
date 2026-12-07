import createPluto from "./pluto.js";

const examples = {
	"Settings and a toast": `local general = astral.settings.section("General")
local enabled = general:switch("enabled", "Show greetings", true, "Greets you when Discord opens")
general:choice("tone", "Tone", {
	astral.settings.option("warm", "Warm"),
	astral.settings.option("dry", "Dry"),
}, "warm")
astral.settings.number("delay", "Delay", { min = 0, max = 10, default = 2, subtitle = "Seconds" })

if enabled then
	astral.time.after(2000, function()
		astral.ui.toast("Hello", $"Welcome back, {astral.discord.user(astral.discord.me()).global_name}")
	end)
end
`,
	"Message decoration": `astral.ui.decorate(astral.Decoration.Username, function(node)
	local message = node:message()
	if message.author.id == astral.discord.me() then
		return astral.Pill("You"):color("#5865F2"):trailing()
	end
end)
`,
	"Bottom sheet": `astral.ui.message_action("Word count", function(node)
	local words = 0
	for _ in node:message().content:gmatch("%S+") do
		words += 1
	end
	astral.ui.sheet({
		title = "Word count",
		items = {
			{ type = "heading", text = $"{words} words" },
			{ type = "buttons", buttons = { { label = "Close", action = "close", style = "primary" } } },
		},
	}, function() end)
end)
`,
	"Pluto syntax": `local squares = {}
for i = 1, 5 do
	squares[#squares + 1] = (|x| -> x * x)(i)
end
print("squares", table.concat(squares, ", "))

class Counter
	function __construct(start)
		self.value = start ?? 0
	end
	function bump()
		self.value += 1
		return self
	end
end

print("counter", new Counter(41):bump().value)
print("json", astral.json.encode({ ok = true, list = { 1, 2, 3 } }))
`,
};

const source = document.getElementById("source");
const output = document.getElementById("output");
const run = document.getElementById("run");
const share = document.getElementById("share");
const picker = document.getElementById("example");

function element(tag, className, text) {
	const node = document.createElement(tag);
	if (className) node.className = className;
	if (text !== undefined) node.textContent = text;
	return node;
}

function heading(text) {
	output.append(element("h2", null, text));
}

function card(...children) {
	const node = element("div", "card");
	node.append(...children);
	output.append(node);
	return node;
}

function pretty(value) {
	return element("pre", null, typeof value === "string" ? value : JSON.stringify(value, null, 2));
}

function settingValue(row) {
	if (row.kind === "button") return "›";
	if (row.kind === "notice") return "ⓘ";
	if (row.kind === "switch") return row.value ? "On" : "Off";
	return JSON.stringify(row.value ?? "");
}

function renderSettings(sections) {
	const visible = sections.filter((section) => section.rows.length > 0);
	if (visible.length === 0) return;
	heading("Settings");
	for (const section of visible) {
		if (section.title) output.append(element("div", "subtitle", section.title));
		for (const row of section.rows) {
			const label = element("div");
			label.append(element("div", null, row.title ?? row.key));
			if (row.subtitle) label.append(element("div", "subtitle", row.subtitle));
			const line = element("div", "row");
			line.append(label, element("div", "value", settingValue(row)));
			card(line);
		}
	}
}

function details(value) {
	const node = element("details");
	node.append(element("summary", "subtitle", "JSON"), pretty(value));
	return node;
}

function sheetItem(item) {
	if (!item || typeof item !== "object") return element("div", "value", String(item));
	switch (item.type) {
		case "heading":
			return element("div", "sheet-heading", item.text ?? "");
		case "text":
			return element("div", null, item.text ?? "");
		case "code":
			return element("pre", "sheet-code", item.text ?? "");
		case "pill":
			return pill(item.label ?? item.text ?? "", item.color);
		case "divider":
			return element("hr");
		case "spacer": {
			const spacer = element("div");
			spacer.style.height = `${item.size ?? 8}px`;
			return spacer;
		}
		case "image": {
			const image = element("img", "sheet-image");
			image.src = item.url ?? "";
			image.alt = "";
			return image;
		}
		case "input": {
			const input = element("input", "sheet-input");
			input.placeholder = item.placeholder ?? "";
			input.value = item.value ?? "";
			return input;
		}
		case "buttons": {
			const row = element("div", item.direction === "column" ? "sheet-column" : "sheet-row");
			for (const button of item.buttons ?? []) {
				row.append(element("button", `sheet-button ${button.style ?? ""}`, button.label ?? button.title ?? ""));
			}
			return row;
		}
		case "row":
		case "column": {
			const group = element("div", item.type === "row" ? "sheet-row" : "sheet-column");
			for (const child of item.items ?? []) group.append(sheetItem(child));
			return group;
		}
		default:
			return element("div", "subtitle", `${item.type ?? "item"} item`);
	}
}

function renderSheets(sheets) {
	if (!Array.isArray(sheets) || sheets.length === 0) return;
	heading("Sheets");
	for (const sheet of sheets) {
		const body = element("div", "sheet");
		if (sheet.title) body.append(element("div", "sheet-title", sheet.title));
		for (const key of ["header", "items", "footer"]) {
			for (const item of Array.isArray(sheet[key]) ? sheet[key] : []) body.append(sheetItem(item));
		}
		card(body, details(sheet));
	}
}

function toastOf(entry) {
	if (Array.isArray(entry)) return { title: entry[0], ...(typeof entry[1] === "object" ? entry[1] : {}) };
	return typeof entry === "object" && entry !== null ? entry : { title: String(entry) };
}

function renderToasts(toasts) {
	if (!Array.isArray(toasts) || toasts.length === 0) return;
	heading("Toasts");
	for (const entry of toasts) {
		const toast = toastOf(entry);
		const body = element("div", "toast");
		body.append(element("div", "sheet-heading", toast.title ?? ""));
		if (toast.content) body.append(element("div", "subtitle", toast.content));
		const buttons = element("div", "sheet-row");
		for (const button of Array.isArray(toast.buttons) ? toast.buttons : []) {
			buttons.append(element("button", "sheet-button", button.content ?? ""));
		}
		if (buttons.childElementCount > 0) body.append(buttons);
		card(body);
	}
}

function pill(text, color) {
	const node = element("span", "pill", text);
	if (typeof color === "string" && color.startsWith("#")) node.style.background = color;
	return node;
}

function renderDecorations(decorations) {
	if (!Array.isArray(decorations) || decorations.length === 0) return;
	heading("Decorations");
	for (const decoration of decorations) {
		const line = element("div", "row");
		const name = element("div", "message-author", "Wumpus ");
		const result = decoration.result;
		if (result && typeof result === "object" && typeof result.text === "string") {
			const badge = pill(result.text, result.color);
			if (result.trailing) name.append(element("span", "subtitle", "Today at 12:00 "), badge);
			else name.append(badge, element("span", "subtitle", " Today at 12:00"));
		} else {
			name.append(element("span", "subtitle", result == null ? "no decoration for the sample message" : JSON.stringify(result)));
		}
		line.append(name, element("div", "value", String(decoration.target ?? "")));
		card(line, details(decoration));
	}
}

function renderList(title, items) {
	if (!Array.isArray(items) || items.length === 0) return;
	heading(title);
	for (const item of items) card(pretty(item));
}

function render(report) {
	output.replaceChildren();
	if (report.error) {
		heading("Error");
		card(element("div", "error", report.error));
	}
	if (report.warnings) {
		heading("Warnings");
		card(pretty(report.warnings));
	}
	renderSettings(Array.isArray(report.settings) ? report.settings : []);
	renderToasts(report.toasts);
	renderSheets(report.sheets);
	renderDecorations(report.decorations);
	renderList("Inserted nodes", report.inserts);
	renderList("Message actions", report.actions);
	renderList("Events", report.events);
	renderList("Timers", report.timers);
	if (Array.isArray(report.logs) && report.logs.length > 0) {
		heading("Log");
		card(pretty(report.logs.join("\n")));
	}
	renderList("Other API calls", report.calls);
}

function encodeShare(text) {
	return btoa(String.fromCharCode(...new TextEncoder().encode(text)));
}

function decodeShare(text) {
	return new TextDecoder().decode(Uint8Array.from(atob(text), (character) => character.charCodeAt(0)));
}

for (const name of Object.keys(examples)) picker.append(new Option(name, name));
picker.addEventListener("change", () => {
	source.value = examples[picker.value];
});

const shared = location.hash.startsWith("#code=") ? location.hash.slice(6) : null;
source.value = shared ? decodeShare(decodeURIComponent(shared)) : examples[picker.value];

share.addEventListener("click", async () => {
	const link = `${location.origin}${location.pathname}#code=${encodeURIComponent(encodeShare(source.value))}`;
	history.replaceState(null, "", link);
	await navigator.clipboard?.writeText(link).catch(() => {});
	share.textContent = "Copied";
	setTimeout(() => (share.textContent = "Copy link"), 1500);
});

source.addEventListener("keydown", (event) => {
	if (event.key === "Tab") {
		event.preventDefault();
		source.setRangeText("\t", source.selectionStart, source.selectionEnd, "end");
	}
	if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
		event.preventDefault();
		run.click();
	}
});

let warnings = [];
const [pluto, harness] = await Promise.all([
	createPluto({ printErr: (line) => warnings.push(line) }),
	fetch("mock.lua", { cache: "no-cache" }).then((response) => response.text()),
]);

run.addEventListener("click", () => {
	warnings = [];
	const reply = pluto.ccall("playground_run", "string", ["string", "string"], [harness, source.value]);
	try {
		render({ ...JSON.parse(reply), warnings: warnings.join("\n") });
	} catch (failure) {
		render({ error: `Unreadable result: ${failure.message}\n${reply}` });
	}
});
run.disabled = false;
run.textContent = "Run";
run.click();
