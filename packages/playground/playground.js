import { engine, setWarningSink } from "./engine.js";
import { attachEditor, completions } from "./editor.js";
import { format } from "./format.js";
import { lint } from "./lint.js";
import { examples } from "./examples.js";
import { download, manifest, permissionsFor, permissionsMap, zip } from "./export.js";
import { element, list } from "./nodes.js";
import { alert, sheet, toast } from "./overlays.js";
import { chatScreen, membersScreen, messageMenu, profileScreen, settingsScreen } from "./screens.js";
import { createStudio } from "./studio.js";
import { attachLayout } from "./layout.js";

const LIVE_DELAY_MS = 350;
const MAX_REPEATS = 20;
const VISIBLE_TOASTS = 3;
const TOAST_MS = 5000;

const source = document.getElementById("source");
const run = document.getElementById("run");
const share = document.getElementById("share");
const formatter = document.getElementById("format");
const live = document.getElementById("live");
const display = document.getElementById("display");
const overlay = document.getElementById("overlay");
const toastLayer = document.getElementById("toasts");
const tabs = document.getElementById("screens");
const consoleTabs = document.getElementById("console-tabs");
const consoleBody = document.getElementById("console-body");
const errorBanner = document.getElementById("error");

const session = {
	report: null,
	warnings: [],
	baseSettings: {},
	settings: {},
	interactions: [],
	generation: 0,
	route: "chat",
	menu: null,
	sheet: null,
	alert: null,
	toasts: [],
	shownToasts: new Set(),
	startSignatures: "",
	timers: new Map(),
	profileTab: "Activity",
	consoleTab: "log",
	problems: [],
};

function longString(text) {
	let level = 0;
	while (text.includes(`]${"=".repeat(level)}]`)) level += 1;
	const equals = "=".repeat(level);
	return `[${equals}[\n${text}]${equals}]`;
}

function stripDocs(text) {
	return text
		.split("\n")
		.filter((line) => !/^\s*(---.*)?$/.test(line))
		.join("\n");
}

function harness(mock, sdk) {
	const state = JSON.stringify({ clock: Date.now(), settings: session.baseSettings, interactions: session.interactions });
	return `PLAYGROUND_SDK, PLAYGROUND_STATE = ${longString(sdk)}, ${longString(state)}\n${mock}`;
}

function mainWarnings(lines) {
	const blocks = [];
	for (const line of lines) {
		if (line.startsWith("Pluto warning:")) blocks.push([line]);
		else if (blocks.length > 0) blocks.at(-1).push(line);
	}
	return blocks.filter((block) => block[0].includes("main.lua")).map((block) => block.join("\n"));
}

function resetGeneration() {
	session.generation += 1;
	session.baseSettings = { ...session.settings };
	session.interactions = [];
	for (const timeout of session.timers.values()) clearTimeout(timeout);
	session.timers.clear();
	session.menu = null;
	session.sheet = null;
	session.alert = null;
	for (const shown of [...session.toasts]) closeToast(shown, false);
}

function push(interaction) {
	if (interaction.kind === "setting") session.settings[interaction.key] = interaction.value;
	session.interactions.push(interaction);
	execute("interaction");
}

function scheduleTimers(report) {
	const generation = session.generation;
	for (const timer of list(report.timers)) {
		const done = timer.cancelled || (!timer.repeating && timer.fired > 0) || timer.fired >= MAX_REPEATS;
		const key = `${timer.index}:${timer.fired}`;
		if (done || session.timers.has(key)) continue;
		const timeout = setTimeout(() => {
			if (generation !== session.generation) return;
			push({ kind: "timer", index: timer.index });
		}, Math.max(16, timer.ms));
		session.timers.set(key, timeout);
	}
}

function signatures(entries) {
	return JSON.stringify(entries.map((entry) => [entry.title, entry.content, entry.tone]));
}

function pickOverlays(report, reason) {
	const step = session.interactions.length;
	const fresh = (entry) => !entry.closed && (entry.step === step && (step > 0 || reason !== "edit"));
	const sheets = list(report.sheets);
	const newest = sheets.filter(fresh).at(-1);
	if (newest) session.sheet = newest.id;
	if (session.sheet && sheets.find((entry) => entry.id === session.sheet)?.closed !== false) session.sheet = null;
	const alerts = list(report.alerts);
	const alertNew = alerts.filter(fresh).at(-1);
	if (alertNew) session.alert = alertNew.id;
	if (session.alert && alerts.find((entry) => entry.id === session.alert)?.closed !== false) session.alert = null;
	const toasts = list(report.toasts);
	const opening = toasts.filter((entry) => entry.step === 0);
	const startChanged = signatures(opening) !== session.startSignatures;
	session.startSignatures = signatures(opening);
	for (const entry of toasts) {
		const key = `${session.generation}:${entry.id}`;
		if (session.shownToasts.has(key) || entry.closed) continue;
		session.shownToasts.add(key);
		if (entry.step === 0 && reason === "edit" && !startChanged) continue;
		showToast(entry);
	}
	for (const shown of session.toasts) {
		const current = toasts.find((entry) => entry.id === shown.entry.id);
		if (current && shown.generation === session.generation) refreshToast(shown, current);
	}
}

function closeToast(shown, notify) {
	clearTimeout(shown.timeout);
	shown.node.classList.add("leaving");
	setTimeout(() => shown.node.remove(), 220);
	session.toasts = session.toasts.filter((candidate) => candidate !== shown);
	if (notify && shown.generation === session.generation && shown.entry.on_close) push({ kind: "toast_closed", toast: shown.entry.id });
}

function toastNode(shown) {
	return toast(shown.entry, {
		press: (button) => push({ kind: "toast_button", toast: shown.entry.id, button }),
		close: () => closeToast(shown, true),
	});
}

function armToast(shown) {
	clearTimeout(shown.timeout);
	const duration = shown.entry.duration ?? TOAST_MS;
	if (duration > 0 && typeof shown.entry.progress !== "number") shown.timeout = setTimeout(() => closeToast(shown, true), duration);
}

function showToast(entry) {
	const shown = { entry, generation: session.generation };
	shown.node = toastNode(shown);
	toastLayer.prepend(shown.node);
	session.toasts.unshift(shown);
	armToast(shown);
	while (session.toasts.length > VISIBLE_TOASTS) closeToast(session.toasts.at(-1), false);
}

function refreshToast(shown, entry) {
	if (entry.closed) return closeToast(shown, false);
	if (JSON.stringify(entry) === JSON.stringify(shown.entry)) return;
	shown.entry = entry;
	const next = toastNode(shown);
	shown.node.replaceWith(next);
	shown.node = next;
	armToast(shown);
}

const context = {
	push,
	navigate(route) {
		session.route = route;
		render();
	},
	openMenu(messageId) {
		session.menu = messageId;
		renderOverlay();
	},
	closeMenu() {
		session.menu = null;
		renderOverlay();
	},
	selectProfileTab(name) {
		session.profileTab = name;
		render();
	},
	get profileTab() {
		return session.profileTab;
	},
};

function screenFor(report) {
	if (session.route === "icons" && studio) return studio.iconScreen();
	if (session.route === "members") return membersScreen(report, context);
	if (session.route === "profile") return profileScreen(report, context);
	if (session.route.startsWith("settings")) return settingsScreen(report, context, session.route);
	return chatScreen(report, context);
}

function renderOverlay() {
	const report = session.report;
	overlay.replaceChildren();
	if (!report) return;
	if (session.menu) overlay.append(messageMenu(report, session.menu, context));
	const open = list(report.sheets).find((entry) => entry.id === session.sheet);
	if (open) {
		overlay.append(
			sheet(open, {
				world: report.world,
				act: (action, value) => push({ kind: "sheet", sheet: open.id, action, value }),
				dismiss: () => push({ kind: "sheet_closed", sheet: open.id }),
			}),
		);
	}
	const shownAlert = list(report.alerts).find((entry) => entry.id === session.alert);
	if (shownAlert) overlay.append(alert(shownAlert, (confirmed) => push({ kind: "alert", alert: shownAlert.id, confirmed })));
}

function renderTabs() {
	for (const button of tabs.querySelectorAll("button")) {
		button.classList.toggle("active", session.route.split("/")[0] === button.dataset.route);
	}
}

function render() {
	const report = session.report;
	if (!report?.world) return;
	const scroller = display.querySelector(".messages");
	const atBottom = !scroller || scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 24;
	display.replaceChildren(screenFor(report));
	const next = display.querySelector(".messages");
	if (next && atBottom) next.scrollTop = next.scrollHeight;
	renderTabs();
	renderOverlay();
	renderConsole();
}

function pre(text) {
	return element("pre", "console-pre", text);
}

function consoleRows(entries, describe) {
	if (entries.length === 0) return [element("div", "console-empty", "Nothing yet.")];
	return entries.map((entry) => {
		const row = element("div", "console-row");
		row.append(...describe(entry));
		return row;
	});
}

function fireButton(label, interaction) {
	const button = element("button", "console-fire", label);
	button.type = "button";
	button.addEventListener("click", () => push(interaction));
	return button;
}

const consoleViews = {
	log: (report) => {
		const lines = [...list(report.logs)];
		if (report.clipboard !== undefined && report.clipboard !== null) lines.push(`clipboard: ${report.clipboard}`);
		return [pre(lines.length > 0 ? lines.join("\n") : "print() and astral.log() output shows here."), ...session.warnings.map((warning) => pre(warning))];
	},
	events: (report) =>
		consoleRows(list(report.events), (entry) => [
			element("code", null, entry.event),
			entry.active ? fireButton("Emit", { kind: "event", index: entry.index }) : element("span", "console-muted", "off"),
		]),
	timers: (report) =>
		consoleRows(list(report.timers), (entry) => [
			element("code", null, `${entry.repeating ? "every" : "after"} ${entry.ms} ms`),
			element("span", "console-muted", entry.cancelled ? "cancelled" : `fired ${entry.fired}×`),
			entry.cancelled ? element("span") : fireButton("Fire now", { kind: "timer", index: entry.index }),
		]),
	calls: (report) =>
		consoleRows(list(report.calls), (entry) => [element("code", null, entry.call), element("span", "console-muted", JSON.stringify(entry.args ?? []))]),
	problems: () => {
		if (session.problems.length === 0) return [element("div", "console-empty", "No problems. Press ⌘S to format.")];
		return session.problems.map((problem) => {
			const row = element("button", `problem-row problem-${problem.severity}`);
			row.type = "button";
			row.append(element("span", "problem-icon"), element("span", "problem-line", `main.lua:${problem.line}`), element("span", "problem-message", problem.message));
			row.addEventListener("click", () => editor.reveal(problem.line));
			return row;
		});
	},
	report: (report) => {
		const { world, ...rest } = report;
		return [pre(JSON.stringify(rest, null, 2))];
	},
};

function renderConsole() {
	const report = session.report;
	if (!report) return;
	for (const button of consoleTabs.querySelectorAll("button")) {
		const name = button.dataset.view;
		button.classList.toggle("active", name === session.consoleTab);
		const count = {
			log: list(report.logs).length,
			problems: session.problems.filter((problem) => problem.severity !== "info").length,
			events: list(report.events).length,
			timers: list(report.timers).length,
			calls: list(report.calls).length,
		}[name];
		button.dataset.count = count ? String(count) : "";
	}
	consoleBody.replaceChildren(...consoleViews[session.consoleTab](report));
	errorBanner.hidden = !report.error;
	errorBanner.textContent = report.error ?? "";
}

let studio;
let pluto;
let mock = "";
let sdk = "";
let warningSink = () => {};
let editor = { refresh() {} };
let permissions = new Map();
let apiEntries;

function relint() {
	session.problems = lint(source.value, { entries: apiEntries, warnings: session.warnings, error: session.report?.error });
	editor.setProblems?.(session.problems);
	consoleTabs.querySelector('[data-view="problems"]')?.classList.toggle("has-errors", session.problems.some((problem) => problem.severity === "error"));
}

function formatSource() {
	editor.replace?.(format(source.value));
}

function execute(reason) {
	if (!pluto) return;
	session.warnings = [];
	const lines = [];
	warningSink = (line) => lines.push(line);
	let report;
	try {
		report = JSON.parse(pluto.run(harness(mock, sdk), source.value));
	} catch (failure) {
		report = { ...(session.report ?? {}), error: `The playground failed: ${failure.message}` };
	}
	session.warnings = mainWarnings(lines);
	session.report = report;
	relint();
	if (report.world) {
		pickOverlays(report, reason);
		scheduleTimers(report);
	}
	render();
	if (!report.world) renderConsole();
}

function encodeShare(text) {
	return btoa(String.fromCharCode(...new TextEncoder().encode(text)));
}

function decodeShare(text) {
	return new TextDecoder().decode(Uint8Array.from(atob(text), (character) => character.charCodeAt(0)));
}

function loadExample(name) {
	source.value = examples[name];
	editor.refresh();
	session.settings = {};
	resetGeneration();
	execute("run");
}

const shared = location.hash.startsWith("#code=") ? location.hash.slice(6) : null;
source.value = shared ? decodeShare(decodeURIComponent(shared)) : examples[Object.keys(examples)[0]];

share.addEventListener("click", async () => {
	formatSource();
	const link = `${location.origin}${location.pathname}#code=${encodeURIComponent(encodeShare(source.value))}`;
	history.replaceState(null, "", link);
	await navigator.clipboard?.writeText(link).catch(() => {});
	share.textContent = "Copied";
	setTimeout(() => (share.textContent = "Copy link"), 1500);
});

let pending;
let linting;
source.addEventListener("input", () => {
	clearTimeout(linting);
	linting = setTimeout(() => {
		relint();
		renderConsole();
	}, LIVE_DELAY_MS);
	if (!live.checked) return;
	clearTimeout(pending);
	pending = setTimeout(() => {
		resetGeneration();
		execute("edit");
	}, LIVE_DELAY_MS);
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
	if (event.key.toLowerCase() === "s" && (event.metaKey || event.ctrlKey)) {
		event.preventDefault();
		formatter.click();
	}
});

formatter.addEventListener("click", () => {
	formatSource();
	resetGeneration();
	execute("run");
});

run.addEventListener("click", () => {
	resetGeneration();
	execute("run");
});

function resetPlugin() {
	session.settings = {};
	resetGeneration();
	execute("run");
}

tabs.addEventListener("click", (event) => {
	const route = event.target.closest("button")?.dataset.route;
	if (route) context.navigate(route);
});

const layout = attachLayout({
	workspace: document.querySelector(".workspace"),
	top: document.querySelector(".workspace-top"),
	editorSplit: document.getElementById("editor-split"),
	panelSplit: document.getElementById("panel-split"),
	panelToggle: document.getElementById("panel-toggle"),
	onPanelShown: renderConsole,
});

consoleTabs.addEventListener("click", (event) => {
	const view = event.target.closest("button")?.dataset.view;
	if (!view) return;
	session.consoleTab = view;
	layout.showPanel();
	renderConsole();
});

function exportPlugin() {
	const name = prompt("Plugin name", "My Plugin");
	if (!name) return;
	formatSource();
	const built = manifest({ name, api: session.report?.api ?? "0.1.51", permissions: permissionsFor(source.value, permissions) });
	download(zip([{ name: `${built.id}/manifest.toml`, text: built.text }, { name: `${built.id}/main.lua`, text: source.value }]), `${built.id}.zip`);
}

function fetchText(path) {
	return fetch(path, { cache: "no-cache" })
		.then((response) => (response.ok ? response.text() : ""))
		.catch(() => "");
}

let fullSdk;
let permissionsToml;
pluto = engine;
setWarningSink((line) => warningSink(line));
[mock, fullSdk, permissionsToml] = await Promise.all([
	fetchText("mock.lua"),
	fetchText("astral.lua"),
	fetchText("permissions.toml"),
]);
sdk = stripDocs(fullSdk);
permissions = permissionsMap(permissionsToml);
editor = attachEditor(source, fullSdk);
apiEntries = completions(fullSdk);
run.disabled = false;
run.textContent = "Run";
execute("run");
studio = createStudio({
	fetchText,
	plugin: {
		examples,
		loadExample,
		reset: resetPlugin,
		exportPlugin,
		rerender: render,
		navigate: (route) => context.navigate(route),
		route: () => (session.route === "icons" ? "chat" : session.route),
		setSource(code) {
			source.value = code;
			editor.refresh();
			resetGeneration();
			execute("edit");
		},
	},
});
