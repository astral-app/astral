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
			{ type = "buttons", buttons = { { title = "Close", action = "close" } } },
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
	renderList("Toasts", report.toasts);
	renderList("Sheets", report.sheets);
	renderList("Decorations", report.decorations);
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
