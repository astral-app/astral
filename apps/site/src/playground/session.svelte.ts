import { completions, stripDocs } from "./editor/sdk.ts";
import type { Positions } from "./flow/scene.ts";
import { loadPlugins, onHostEvent, onPluginUpdate, type HostEvent, type PluginFile } from "./engine/preview.ts";
import { Runner } from "./engine/runner.ts";
import { enumLiterals, format, lint, type ApiEntry, type EnumLiteral, type Problem } from "./engine/tools.ts";
import { examples } from "./examples.ts";
import { download, manifest, permissionsFor, permissionsMap, zip } from "./export.ts";
import { list, type Context, type Interaction, type Report, type ToastEntry } from "./sim/report.ts";
import mock from "../../../../packages/playground/mock.lua?raw";
import sdk from "../../../../packages/sdk/library/astral.lua?raw";
import permissions from "../../../../packages/sdk/permissions.toml?raw";
import { sharedLink } from "./share.ts";
import type { Happened } from "./sim/timeline.ts";
import { SAMPLE_GATEWAY } from "./sim/gateway.ts";

const CORE_SYNC_MS = 400;
const CORE_ERROR_LEVEL = 3;

const LIVE_DELAY_MS = 350;
const MAX_REPEATS = 20;
const VISIBLE_TOASTS = 3;
const TOAST_MS = 5000;
const MOCK_API = /^\s*api = "([^"]+)",$/m;

export type ConsoleTab = "log" | "timeline" | "device" | "wire" | "problems" | "events" | "timers" | "calls" | "report";
export type RunReason = "run" | "edit" | "interaction";

export type ShownToast = { key: string; entry: ToastEntry; generation: number; timeout?: ReturnType<typeof setTimeout> };

function longString(text: string): string {
	let level = 0;
	while (text.includes(`]${"=".repeat(level)}]`)) level += 1;
	const equals = "=".repeat(level);
	return `[${equals}[\n${text}]${equals}]`;
}

function mainWarnings(lines: string[]): string[] {
	const blocks: string[][] = [];
	for (const line of lines) {
		if (line.startsWith("Pluto warning:")) blocks.push([line]);
		else if (blocks.length > 0) blocks[blocks.length - 1].push(line);
	}
	return blocks.filter((block) => block[0].includes("main.lua")).map((block) => block.join("\n"));
}

function signatures(entries: ToastEntry[]): string {
	return JSON.stringify(entries.map((entry) => [entry.title, entry.content, entry.tone]));
}

export function fetchText(path: string): Promise<string> {
	return fetch(path, { cache: "no-cache" })
		.then((response) => (response.ok ? response.text() : ""))
		.catch(() => "");
}

const DEVICE_BRIDGE = "http://127.0.0.1:9325";

export class Session {
	source = $state("");
	report = $state<Report | null>(null);
	warnings = $state<string[]>([]);
	problems = $state<Problem[]>([]);
	route = $state("chat");
	menu = $state<string | null>(null);
	sheet = $state<number | null>(null);
	alert = $state<number | null>(null);
	toasts = $state<ShownToast[]>([]);
	profileTab = $state("Activity");
	consoleTab = $state<ConsoleTab>("log");
	live = $state(true);
	ready = $state(false);
	flowPositions = $state<Positions>({});
	entries = $state<Map<string, ApiEntry>>(new Map());
	literals: EnumLiteral[] = [];
	sdkText = $state("");
	happened = $state.raw<Happened[]>([]);
	deviceNotice = $state<string | null>(null);

	settings: Record<string, unknown> = {};
	private baseSettings: Record<string, unknown> = {};
	private interactions: Interaction[] = [];
	private generation = 0;
	private generationStarted = performance.now();
	private shownToasts = new Set<string>();
	private startSignatures = "";
	private timers = new Map<string, ReturnType<typeof setTimeout>>();
	private mock = "";
	private mockApi = "";
	private sdk = "";
	private permissions = new Map<string, string>();
	private pendingRun?: ReturnType<typeof setTimeout>;
	private pendingLint?: ReturnType<typeof setTimeout>;
	private runner = new Runner();
	coreRevision = $state(0);
	coreFailure = $state<string | null>(null);
	private coreTimer: number | undefined;

	readonly context: Context;

	constructor() {
		onHostEvent((event) => this.coreEvent(event));
		onPluginUpdate(() => (this.coreRevision += 1));
		const session = this;
		this.context = {
			push: (interaction) => this.push(interaction),
			navigate: (route) => this.navigate(route),
			openMenu: (id) => (this.menu = id),
			closeMenu: () => (this.menu = null),
			selectProfileTab: (name) => (this.profileTab = name),
			get profileTab() {
				return session.profileTab;
			},
		};
		this.source = examples[Object.keys(examples)[0]];
	}

	load() {
		this.mock = mock;
		this.mockApi = MOCK_API.exec(mock)?.[1] ?? "";
		this.sdkText = sdk;
		this.sdk = stripDocs(sdk);
		this.permissions = permissionsMap(permissions);
		this.entries = completions(sdk);
		this.literals = enumLiterals(sdk);
		this.ready = true;
		this.execute("run");
	}

	navigate(route: string) {
		this.route = route;
	}

	private harness(): string {
		const state = JSON.stringify({ clock: Date.now(), settings: this.baseSettings, interactions: this.interactions });
		return `PLAYGROUND_SDK, PLAYGROUND_STATE = ${longString(this.sdk)}, ${longString(state)}\n${this.mock}`;
	}

	resetGeneration() {
		this.generation += 1;
		this.baseSettings = { ...this.settings };
		this.interactions = [];
		this.happened = [];
		this.generationStarted = performance.now();
		for (const timeout of this.timers.values()) clearTimeout(timeout);
		this.timers.clear();
		this.menu = null;
		this.sheet = null;
		this.alert = null;
		for (const shown of [...this.toasts]) this.closeToast(shown, false);
	}

	push(interaction: Interaction) {
		if (interaction.kind === "setting" && typeof interaction.key === "string") this.settings[interaction.key] = interaction.value;
		this.interactions.push(interaction);
		this.happened = [...this.happened, { interaction, at: performance.now() - this.generationStarted }];
		this.execute("interaction");
	}

	playGateway() {
		const generation = this.generation;
		SAMPLE_GATEWAY.forEach(({ after, type, data }, index) => {
			const timeout = setTimeout(() => {
				this.timers.delete(`gateway:${index}`);
				if (generation === this.generation) this.push({ kind: "gateway", type, seq: index + 1, data });
			}, after);
			this.timers.set(`gateway:${index}`, timeout);
		});
	}

	private scheduleTimers(report: Report) {
		const generation = this.generation;
		for (const timer of list(report.timers)) {
			const done = timer.cancelled || (!timer.repeating && timer.fired > 0) || timer.fired >= MAX_REPEATS;
			const key = `${timer.index}:${timer.fired}`;
			if (done || this.timers.has(key)) continue;
			const timeout = setTimeout(() => {
				if (generation === this.generation) this.push({ kind: "timer", index: timer.index });
			}, Math.max(16, timer.ms));
			this.timers.set(key, timeout);
		}
	}

	private pickOverlays(report: Report, reason: RunReason) {
		const step = this.interactions.length;
		const fresh = (entry: { closed?: boolean; step: number }) => !entry.closed && entry.step === step && (step > 0 || reason !== "edit");
		const sheets = list(report.sheets);
		const newestSheet = sheets.filter(fresh).at(-1);
		if (newestSheet) this.sheet = newestSheet.id;
		if (this.sheet !== null && sheets.find((entry) => entry.id === this.sheet)?.closed !== false) this.sheet = null;
		const alerts = list(report.alerts);
		const newestAlert = alerts.filter(fresh).at(-1);
		if (newestAlert) this.alert = newestAlert.id;
		if (this.alert !== null && alerts.find((entry) => entry.id === this.alert)?.closed !== false) this.alert = null;
		const toasts = list(report.toasts);
		const opening = toasts.filter((entry) => entry.step === 0);
		const startChanged = signatures(opening) !== this.startSignatures;
		this.startSignatures = signatures(opening);
		for (const entry of toasts) {
			const key = `${this.generation}:${entry.id}`;
			if (this.shownToasts.has(key) || entry.closed) continue;
			this.shownToasts.add(key);
			if (entry.step === 0 && reason === "edit" && !startChanged) continue;
			this.showToast(entry, key);
		}
		for (const shown of this.toasts) {
			const current = toasts.find((entry) => entry.id === shown.entry.id);
			if (current && shown.generation === this.generation) this.refreshToast(shown, current);
		}
	}

	closeToast(shown: ShownToast, notify: boolean) {
		clearTimeout(shown.timeout);
		this.toasts = this.toasts.filter((candidate) => candidate.key !== shown.key);
		if (notify && shown.generation === this.generation && shown.entry.on_close) this.push({ kind: "toast_closed", toast: shown.entry.id });
	}

	pressToast(shown: ShownToast, button: number) {
		this.push({ kind: "toast_button", toast: shown.entry.id, button });
	}

	private armToast(shown: ShownToast) {
		clearTimeout(shown.timeout);
		const duration = shown.entry.duration ?? TOAST_MS;
		if (duration > 0 && typeof shown.entry.progress !== "number") shown.timeout = setTimeout(() => this.closeToast(shown, true), duration);
	}

	private showToast(entry: ToastEntry, key: string) {
		const shown: ShownToast = { key, entry, generation: this.generation };
		this.toasts = [shown, ...this.toasts];
		this.armToast(shown);
		while (this.toasts.length > VISIBLE_TOASTS) this.closeToast(this.toasts[this.toasts.length - 1], false);
	}

	private refreshToast(shown: ShownToast, entry: ToastEntry) {
		if (entry.closed) return this.closeToast(shown, false);
		if (JSON.stringify(entry) === JSON.stringify(shown.entry)) return;
		shown.entry = entry;
		this.toasts = [...this.toasts];
		this.armToast(shown);
	}

	relint() {
		this.problems = lint(this.source, { entries: this.entries, literals: this.literals, warnings: this.warnings, error: this.report?.error });
	}

	async execute(reason: RunReason) {
		if (!this.ready) return;
		const result = await this.runner.run(this.harness(), this.source);
		if (!result) return;
		let report: Report;
		try {
			if (result.failure !== undefined) throw new Error(result.failure);
			report = JSON.parse(result.output ?? "") as Report;
		} catch (failure) {
			report = { ...(this.report ?? {}), error: `The playground failed: ${(failure as Error).message}` };
		}
		this.warnings = mainWarnings(result.warnings);
		this.report = report;
		this.relint();
		if (report.world) {
			this.pickOverlays(report, reason);
			this.scheduleTimers(report);
		}
	}

	edited(source: string) {
		this.source = source;
		clearTimeout(this.pendingLint);
		this.pendingLint = setTimeout(() => this.relint(), LIVE_DELAY_MS);
		if (!this.live) return;
		clearTimeout(this.pendingRun);
		this.pendingRun = setTimeout(() => {
			this.resetGeneration();
			this.execute("edit");
		}, LIVE_DELAY_MS);
	}

	replaceSource(source: string) {
		this.source = source;
		this.resetGeneration();
		this.execute("edit");
	}

	run() {
		this.resetGeneration();
		this.execute("run");
	}

	formatted(): string {
		return format(this.source);
	}

	open(source: string, positions: Positions = {}) {
		this.source = source;
		this.flowPositions = positions;
		this.settings = {};
		this.run();
	}

	loadExample(name: string) {
		this.open(examples[name] ?? this.source);
	}

	apiVersion(): string {
		return this.report?.api ?? this.mockApi;
	}

	permissionsOf(source: string): string[] {
		return permissionsFor(source, this.permissions);
	}

	reset() {
		this.settings = {};
		this.run();
	}

	async share(title: string): Promise<string> {
		const link = await sharedLink({ title, source: this.source, positions: $state.snapshot(this.flowPositions) });
		history.replaceState(null, "", link);
		await navigator.clipboard?.writeText(link).catch(() => {});
		return link;
	}

	async pushToDevice(name: string): Promise<boolean> {
		const built = manifest({ name, api: this.apiVersion(), permissions: this.permissionsOf(this.source) });
		try {
			const response = await fetch(`${DEVICE_BRIDGE}/push`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ manifest: built.text, main: this.source }) });
			const reply = await response.text();
			this.deviceNotice = response.ok ? `Pushed ${built.id} to the device.` : `The device refused the push: ${reply}`;
			return response.ok;
		} catch {
			this.deviceNotice = "No device bridge is running. Start one with cargo astral dev bridge, then push again.";
			return false;
		}
	}

	pluginFiles(name = "Playground"): PluginFile[] {
		const built = manifest({ name, api: this.apiVersion(), permissions: this.permissionsOf(this.source) });
		return [
			{ name: `${built.id}/manifest.toml`, text: built.text },
			{ name: `${built.id}/main.lua`, text: this.source },
		];
	}

	syncCore(delay = CORE_SYNC_MS) {
		window.clearTimeout(this.coreTimer);
		this.coreTimer = window.setTimeout(() => void this.loadIntoCore(), delay);
	}

	private async loadIntoCore() {
		this.coreFailure = null;
		try {
			const loaded = await loadPlugins(this.pluginFiles());
			if (loaded.some((plugin) => plugin.failed) && !this.coreFailure) this.coreFailure = "The plugin stopped in astral's core.";
		} catch (failure) {
			this.coreFailure = `astral's core could not load the plugin: ${(failure as Error).message}`;
		}
		this.coreRevision += 1;
	}

	private coreEvent(event: HostEvent) {
		if ("platform" in event && event.platform === "recordFailure") this.coreFailure = String(event.arguments[2] ?? "The plugin stopped in astral's core.");
		if ("log" in event && event.log >= CORE_ERROR_LEVEL && event.category === "plugin") this.coreFailure = event.message;
	}

	exportPlugin(name: string) {
		const built = manifest({ name, api: this.apiVersion(), permissions: this.permissionsOf(this.source) });
		download(
			zip([
				{ name: `${built.id}/manifest.toml`, text: built.text },
				{ name: `${built.id}/main.lua`, text: this.source },
			]),
			`${built.id}.zip`,
		);
	}
}
