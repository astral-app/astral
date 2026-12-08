import { format } from "./format.js";

const EVENT = "#c2410c";
const ACTION = "#2563eb";
const FLOW = "#6b7280";
const DATA = "#059669";
const SETTING = "#7c3aed";
const VARIABLE = "#0891b2";
const MAX_DEPTH = 64;

const text = (name, label, value = "") => ({ name, label, kind: "text", control: { type: "text", default: value } });
const number = (name, label, value = 0) => ({ name, label, kind: "number", control: { type: "number", default: value } });
const flag = (name, label, value = false) => ({ name, label, kind: "boolean", control: { type: "boolean", default: value } });
const any = (name, label, value = "") => ({ name, label, kind: "any", control: { type: "text", default: value } });
const field = (name, label, type, value, extra = {}) => ({ name, label, control: { type, default: value, ...extra } });
const exec = (name = "exec", label = "") => ({ name, label, kind: "exec" });
const out = (name, label, kind) => ({ name, label, kind });

export function luaString(value) {
	const escaped = String(value ?? "")
		.replace(/\\/g, "\\\\")
		.replace(/"/g, '\\"')
		.replace(/\n/g, "\\n")
		.replace(/\r/g, "\\r")
		.replace(/\t/g, "\\t");
	return `"${escaped}"`;
}

function stringy(expression) {
	return /^"(?:[^"\\]|\\.)*"$/.test(expression) ? expression : `tostring(${expression})`;
}

function numeric(expression) {
	return /^-?\d+(\.\d+)?$/.test(expression) ? expression : `(tonumber(${expression}) or 0)`;
}

function renamedUnused(names, text) {
	return names
		.split(",")
		.map((name) => name.trim())
		.map((name) => (name && !new RegExp(`\\b${name}\\b`).test(text) ? `_${name}` : name))
		.join(", ");
}

function unusedLocals(open, body) {
	const text = body.join("\n");
	return open.filter((line) => {
		const local = line.match(/^local (\w+) =/);
		return !local || new RegExp(`\\b${local[1]}\\b`).test(text);
	});
}

function unusedParameters(open, body) {
	const header = open.findIndex((line) => /fn\(/.test(line));
	if (header < 0) return open;
	const text = [...open.slice(header + 1), ...body].join("\n");
	return open.map((line, index) => (index === header ? line.replace(/fn\(([^)]*)\)/, (_, names) => `fn(${renamedUnused(names, text)})`) : line));
}

function literal(kind, value) {
	if (kind === "number") return String(Number(value) || 0);
	if (kind === "boolean") return value ? "true" : "false";
	if (kind === "any" && value !== "" && !Number.isNaN(Number(value))) return String(Number(value));
	return luaString(value);
}

const events = {
	start: {
		title: "On start",
		description: "Runs once when the plugin starts",
		outputs: [exec("then")],
		open: () => ({ open: [], close: [] }),
	},
	message: {
		title: "On message",
		description: "Runs for every new message",
		outputs: [exec("then"), out("content", "Content", "text"), out("author", "Author", "text"), out("author_id", "Author ID", "text"), out("channel", "Channel ID", "text")],
		open: () => ({ open: ["astral.events.on(astral.Event.MessageCreate, fn(event)"], close: ["end)"] }),
		value: {
			content: () => "event.message.content",
			author: () => "(event.message.author.global_name ?? event.message.author.username)",
			author_id: () => "event.message.author.id",
			channel: () => "event.message.channel_id",
		},
	},
	command: {
		title: "Slash command",
		description: "Adds a slash command with one text option",
		fields: [field("name", "Name", "text", "echo"), field("description", "Description", "text", "Says it back")],
		outputs: [exec("then"), out("text", "Text", "text"), out("channel", "Channel ID", "text")],
		open: (values) => ({
			open: [
				"astral.commands.register({",
				`name = ${luaString(String(values.name || "command").toLowerCase())},`,
				`description = ${luaString(values.description)},`,
				'options = { { name = "text", description = "Text", required = false } },',
				"execute = fn(args, context)",
			],
			close: ["end,", "})"],
		}),
		value: { text: () => '(args.text ?? "")', channel: () => "context.channel_id" },
	},
	message_action: {
		title: "Message action",
		description: "Adds a row to the message long-press menu",
		fields: [field("label", "Label", "text", "My action"), field("icon", "Icon", "text", "ic_text")],
		outputs: [exec("then"), out("content", "Content", "text"), out("author", "Author", "text"), out("message", "Message ID", "text"), out("channel", "Channel ID", "text")],
		open: (values) => ({ open: [`astral.ui.message_action(${luaString(values.label)}, fn(node)`, "local message = node:message()"], close: [`end, { icon = ${luaString(values.icon)} })`] }),
		value: {
			content: () => "message.content",
			author: () => "(message.author.global_name ?? message.author.username)",
			message: () => "message.id",
			channel: () => "message.channel_id",
		},
	},
	composer_button: {
		title: "Composer button",
		description: "Adds a button next to the chat input",
		fields: [field("key", "Key", "text", "button"), field("label", "Label", "text", "Button"), field("icon", "Icon", "text", "ic_wave")],
		outputs: [exec("then")],
		open: (values) => ({
			open: [`astral.ui.composer_button(${luaString(values.key)}, { label = ${luaString(values.label)}, icon = ${luaString(values.icon)} }, fn()`],
			close: ["end)"],
		}),
	},
	every: {
		title: "Every",
		description: "Runs repeatedly",
		fields: [field("ms", "Milliseconds", "number", 2000)],
		outputs: [exec("then")],
		open: (values) => ({ open: [`astral.time.every(${Number(values.ms) || 1000}, fn()`], close: ["end)"] }),
	},
	after: {
		title: "After",
		description: "Runs once after a delay",
		fields: [field("ms", "Milliseconds", "number", 1000)],
		outputs: [exec("then")],
		open: (values) => ({ open: [`astral.time.after(${Number(values.ms) || 0}, fn()`], close: ["end)"] }),
	},
	setting_change: {
		title: "Setting changed",
		description: "Runs when a setting changes",
		fields: [field("key", "Setting key", "text", "enabled")],
		outputs: [exec("then"), out("value", "Value", "any")],
		open: (values) => ({ open: [`astral.settings.on_change(${luaString(values.key)}, fn(value)`], close: ["end)"] }),
		value: { value: () => "value" },
	},
};

const settings = {
	switch_setting: {
		title: "Switch setting",
		fields: [field("key", "Key", "text", "enabled"), field("title", "Title", "text", "Enabled"), field("default", "On by default", "boolean", true)],
		outputs: [out("value", "Value", "boolean")],
		declare: (values) => `astral.settings.switch(${luaString(values.key)}, ${luaString(values.title)}, ${values.default ? "true" : "false"})`,
		value: { value: (values) => `astral.settings.get(${luaString(values.key)})` },
	},
	text_setting: {
		title: "Text setting",
		fields: [field("key", "Key", "text", "greeting"), field("title", "Title", "text", "Greeting"), field("default", "Default", "text", "Hello")],
		outputs: [out("value", "Value", "text")],
		declare: (values) => `astral.settings.text(${luaString(values.key)}, ${luaString(values.title)}, ${luaString(values.default)})`,
		value: { value: (values) => `astral.settings.get(${luaString(values.key)})` },
	},
	number_setting: {
		title: "Number setting",
		fields: [field("key", "Key", "text", "count"), field("title", "Title", "text", "Count"), field("min", "Min", "number", 0), field("max", "Max", "number", 10), field("default", "Default", "number", 3)],
		outputs: [out("value", "Value", "number")],
		declare: (values) =>
			`astral.settings.number(${luaString(values.key)}, ${luaString(values.title)}, { min = ${Number(values.min) || 0}, max = ${Number(values.max) || 0}, default = ${Number(values.default) || 0} })`,
		value: { value: (values) => `astral.settings.get(${luaString(values.key)})` },
	},
};

const actions = {
	toast: {
		title: "Show toast",
		fields: [field("style", "Style", "select", "success", { options: ["success", "info", "warning", "error"] })],
		inputs: [exec(), text("title", "Title", "Hello"), any("content", "Content", "")],
		statement: (input, values) => `astral.toasts.${values.style || "info"}(${input("title")}, { content = ${stringy(input("content"))} })`,
	},
	print: { title: "Print", inputs: [exec(), any("value", "Value", "Hello")], statement: (input) => `print(${input("value")})` },
	copy: { title: "Copy to clipboard", inputs: [exec(), text("text", "Text", "")], statement: (input) => `astral.ui.copy(${input("text")})` },
	insert_text: { title: "Insert into chat input", inputs: [exec(), text("text", "Text", "👋 ")], statement: (input) => `astral.ui.insert_text(${input("text")})` },
	open_link: { title: "Open link", inputs: [exec(), text("url", "URL", "https://astral.llc")], statement: (input) => `astral.ui.open(${input("url")})` },
	alert: {
		title: "Show alert",
		inputs: [exec(), text("title", "Title", "Heads up"), text("message", "Message", "")],
		statement: (input) => `astral.ui.alert(${input("title")}, ${input("message")})`,
	},
	haptic: {
		title: "Haptic tap",
		fields: [field("strength", "Strength", "select", "light", { options: ["light", "medium", "heavy"] })],
		inputs: [exec()],
		statement: (_, values) => `astral.ui.haptic(${luaString(values.strength)})`,
	},
	reply: { title: "Reply (slash command)", inputs: [exec(), text("text", "Text", "Done")], statement: (input) => `return ${input("text")}`, terminal: true },
	set_variable: {
		title: "Set variable",
		color: VARIABLE,
		fields: [field("name", "Name", "text", "count")],
		inputs: [exec(), any("value", "Value", "0")],
		statement: (input, values) => `state[${luaString(values.name)}] = ${input("value")}`,
		usesState: true,
	},
	add_variable: {
		title: "Add to variable",
		color: VARIABLE,
		fields: [field("name", "Name", "text", "count")],
		inputs: [exec(), number("amount", "Amount", 1)],
		statement: (input, values) => `state[${luaString(values.name)}] = (state[${luaString(values.name)}] or 0) + ${input("amount")}`,
		usesState: true,
	},
};

const data = {
	text_value: { title: "Text", fields: [field("value", "Text", "text", "Hello")], outputs: [out("value", "", "text")], value: { value: (values) => luaString(values.value) } },
	number_value: { title: "Number", fields: [field("value", "Number", "number", 1)], outputs: [out("value", "", "number")], value: { value: (values) => String(Number(values.value) || 0) } },
	boolean_value: { title: "Yes or no", fields: [field("value", "Yes", "boolean", true)], outputs: [out("value", "", "boolean")], value: { value: (values) => (values.value ? "true" : "false") } },
	join: {
		title: "Join text",
		inputs: [any("a", "A", "Hello, "), any("b", "B", "world")],
		outputs: [out("value", "", "text")],
		value: { value: (_, input) => `(${stringy(input("a"))} .. ${stringy(input("b"))})` },
	},
	upper: { title: "Upper case", inputs: [text("a", "Text", "")], outputs: [out("value", "", "text")], value: { value: (_, input) => `(${stringy(input("a"))}):upper()` } },
	lower: { title: "Lower case", inputs: [text("a", "Text", "")], outputs: [out("value", "", "text")], value: { value: (_, input) => `(${stringy(input("a"))}):lower()` } },
	length: { title: "Length", inputs: [text("a", "Text", "")], outputs: [out("value", "", "number")], value: { value: (_, input) => `#${stringy(input("a"))}` } },
	contains: {
		title: "Contains",
		inputs: [text("a", "Text", ""), text("b", "Part", "")],
		outputs: [out("value", "", "boolean")],
		value: { value: (_, input) => `((${stringy(input("a"))}):find(${input("b")}, 1, true) ~= nil)` },
	},
	equals: { title: "Equals", inputs: [any("a", "A", ""), any("b", "B", "")], outputs: [out("value", "", "boolean")], value: { value: (_, input) => `(${input("a")} == ${input("b")})` } },
	greater: { title: "Greater than", inputs: [number("a", "A", 0), number("b", "B", 0)], outputs: [out("value", "", "boolean")], value: { value: (_, input) => `(${numeric(input("a"))} > ${numeric(input("b"))})` } },
	not_value: { title: "Not", inputs: [flag("a", "Value", false)], outputs: [out("value", "", "boolean")], value: { value: (_, input) => `(not ${input("a")})` } },
	and_value: { title: "And", inputs: [flag("a", "A", true), flag("b", "B", true)], outputs: [out("value", "", "boolean")], value: { value: (_, input) => `(${input("a")} and ${input("b")})` } },
	or_value: { title: "Or", inputs: [flag("a", "A", false), flag("b", "B", false)], outputs: [out("value", "", "boolean")], value: { value: (_, input) => `(${input("a")} or ${input("b")})` } },
	add: { title: "Add", inputs: [number("a", "A", 0), number("b", "B", 1)], outputs: [out("value", "", "number")], value: { value: (_, input) => `(${numeric(input("a"))} + ${numeric(input("b"))})` } },
	random: { title: "Random number", inputs: [number("a", "Min", 1), number("b", "Max", 6)], outputs: [out("value", "", "number")], value: { value: (_, input) => `math.random(${input("a")}, ${input("b")})` } },
	get_variable: {
		title: "Get variable",
		color: VARIABLE,
		fields: [field("name", "Name", "text", "count")],
		outputs: [out("value", "", "any")],
		value: { value: (values) => `(state[${luaString(values.name)}] or 0)` },
		usesState: true,
	},
	me: { title: "My user ID", outputs: [out("value", "", "text")], value: { value: () => "astral.discord.me()" } },
	now: { title: "Time now (ms)", outputs: [out("value", "", "number")], value: { value: () => "astral.time.now_ms()" } },
};

const flow = {
	branch: {
		title: "Branch",
		inputs: [exec(), flag("condition", "Condition", true)],
		outputs: [exec("true", "True"), exec("false", "False")],
	},
};

function tagged(group, color, role) {
	return Object.fromEntries(Object.entries(group).map(([type, spec]) => [type, { color, ...spec, role }]));
}

const types = {
	...tagged(events, EVENT, "event"),
	...tagged(settings, SETTING, "setting"),
	...tagged(actions, ACTION, "action"),
	...tagged(flow, FLOW, "branch"),
	...tagged(data, DATA, "data"),
};

for (const spec of Object.values(types)) {
	if (spec.role === "action") spec.outputs = [exec("then")];
}

export const pluginLibrary = {
	types,
	categories: [
		{ name: "Events", types: Object.keys(events) },
		{ name: "Actions", types: Object.keys(actions) },
		{ name: "Flow", types: Object.keys(flow) },
		{ name: "Settings", types: Object.keys(settings) },
		{ name: "Values", types: Object.keys(data) },
	],
};

export function compilePlugin(graph) {
	const nodes = new Map(graph.nodes.map((node) => [node.id, node]));
	const incoming = (id, pin) => graph.links.find((link) => link.to.node === id && link.to.pin === pin);
	const next = (id, pin) => graph.links.find((link) => link.from.node === id && link.from.pin === pin)?.to.node;
	let usesState = graph.nodes.some((node) => types[node.type]?.usesState);

	function input(node, name, depth) {
		const link = incoming(node.id, name);
		if (link && nodes.has(link.from.node)) return expression(nodes.get(link.from.node), link.from.pin, depth + 1);
		const pin = types[node.type].inputs.find((entry) => entry.name === name);
		return literal(pin.kind, node.values[name] ?? pin.control?.default);
	}

	function expression(node, pin, depth) {
		const spec = types[node.type];
		const value = spec?.value?.[pin];
		if (!value || depth > MAX_DEPTH) return "nil";
		return value(node.values, (name) => input(node, name, depth), node);
	}

	function chain(id, seen) {
		const lines = [];
		let current = id;
		while (current !== undefined && !seen.has(current)) {
			seen.add(current);
			const node = nodes.get(current);
			const spec = types[node?.type];
			if (!spec) break;
			if (spec.role === "branch") {
				lines.push(`if ${input(node, "condition", 0)} then`, ...chain(next(node.id, "true"), new Set(seen)));
				const otherwise = chain(next(node.id, "false"), new Set(seen));
				if (otherwise.length > 0) lines.push("else", ...otherwise);
				lines.push("end");
				break;
			}
			if (spec.role !== "action") break;
			lines.push(spec.statement((name) => input(node, name, 0), node.values));
			if (spec.terminal) break;
			current = next(node.id, "then");
		}
		return lines;
	}

	const ordered = [...graph.nodes].sort((left, right) => left.y - right.y || left.x - right.x);
	const declarations = ordered.filter((node) => types[node.type]?.role === "setting").map((node) => types[node.type].declare(node.values));
	const blocks = [];
	for (const node of ordered.filter((entry) => types[entry.type]?.role === "event")) {
		const { open, close } = types[node.type].open(node.values);
		const body = chain(next(node.id, "then"), new Set());
		blocks.push([...unusedParameters(unusedLocals(open, body), body), ...body, ...close].join("\n"));
	}
	usesState ||= blocks.some((block) => block.includes("state["));
	const parts = [];
	if (usesState) parts.push("local state = {}");
	if (declarations.length > 0) parts.push(declarations.join("\n"));
	parts.push(...blocks.filter((block) => block.trim() !== ""));
	if (parts.length === 0) return "-- Add an event node from the left, then wire actions to it.\n";
	return format(parts.join("\n\n"));
}

const link = (fromNode, fromPin, toNode, toPin) => ({ from: { node: fromNode, pin: fromPin }, to: { node: toNode, pin: toPin } });

export const pluginBlueprints = {
	"Greeting toast": {
		nodes: [
			{ id: 1, type: "switch_setting", x: 20, y: 20, values: { key: "greet", title: "Greet me", default: true } },
			{ id: 2, type: "start", x: 20, y: 200, values: {} },
			{ id: 3, type: "branch", x: 250, y: 200, values: { condition: true } },
			{ id: 4, type: "toast", x: 470, y: 160, values: { style: "success", title: "Hello", content: "Welcome back" } },
		],
		links: [link(2, "then", 3, "exec"), link(1, "value", 3, "condition"), link(3, "true", 4, "exec")],
	},
	"Shout command": {
		nodes: [
			{ id: 1, type: "command", x: 20, y: 40, values: { name: "shout", description: "Says it louder" } },
			{ id: 2, type: "upper", x: 290, y: 200, values: { a: "" } },
			{ id: 3, type: "join", x: 480, y: 220, values: { a: "", b: "!!" } },
			{ id: 4, type: "reply", x: 700, y: 40, values: { text: "" } },
		],
		links: [link(1, "then", 4, "exec"), link(1, "text", 2, "a"), link(2, "value", 3, "a"), link(3, "value", 4, "text")],
	},
	"Busy channel": {
		nodes: [
			{ id: 1, type: "message", x: 20, y: 40, values: {} },
			{ id: 2, type: "add_variable", x: 300, y: 40, values: { name: "seen", amount: 1 } },
			{ id: 3, type: "get_variable", x: 300, y: 230, values: { name: "seen" } },
			{ id: 4, type: "greater", x: 500, y: 230, values: { a: 0, b: 2 } },
			{ id: 5, type: "branch", x: 540, y: 40, values: { condition: false } },
			{ id: 6, type: "toast", x: 760, y: 20, values: { style: "warning", title: "Busy channel", content: "" } },
		],
		links: [link(1, "then", 2, "exec"), link(2, "then", 5, "exec"), link(3, "value", 4, "a"), link(4, "value", 5, "condition"), link(5, "true", 6, "exec"), link(3, "value", 6, "content")],
	},
};
