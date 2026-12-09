import { Directory, File } from "@bjorn3/browser_wasi_shim";

import { createPluto, type Pluto } from "./pluto.ts";

export type PhoenixNode = { kind: string; props: Record<string, unknown>; children: PhoenixNode[] };

export type PreviewKind = "sheet" | "toast" | "insert" | "decoration";

const ROOT = "astral";
const PUMP_MS = 100;

const files = new Directory(new Map());
let compiling: Promise<WebAssembly.Module> | undefined;
let loading: Promise<Pluto> | undefined;

function previewModule(): Promise<WebAssembly.Module> {
	compiling ??= WebAssembly.compileStreaming(fetch("preview.wasm"));
	compiling.catch(() => (compiling = undefined));
	return compiling;
}

function previewEngine(): Promise<Pluto> {
	loading ??= previewModule().then((module) => createPluto(module, (line) => pluginLog.forEach((listener) => listener(line)), files));
	loading.catch(() => (loading = undefined));
	return loading;
}

export async function phoenixPreview(kind: PreviewKind, spec: unknown): Promise<PhoenixNode> {
	const engine = await previewEngine();
	return engine.tool<PhoenixNode>("phoenix_preview", JSON.stringify({ kind, spec }));
}

export type WireReplay = { batches: number; tree: PhoenixNode | null };

export async function wireReplay(dump: string, through: number): Promise<WireReplay> {
	const engine = await previewEngine();
	return engine.tool<WireReplay>("wire_replay", JSON.stringify({ dump, through }));
}

export type WireDifference = { change: "prop" | "added" | "removed"; path: string; name?: string; before?: unknown; after?: unknown; nodes?: number };

export type WireDiff = { differences: WireDifference[]; truncated: boolean };

export async function wireDiff(before: string, beforeThrough: number, after: string, afterThrough: number): Promise<WireDiff> {
	const engine = await previewEngine();
	return engine.tool<WireDiff>("wire_diff", JSON.stringify({ before, before_through: beforeThrough, after, after_through: afterThrough }));
}

export type Transition = { label: string; kind: "tap" | "long"; x: number; y: number; from: number; to: number };

export type CapturedScreen = { properties: (string | null)[]; batches: string[]; flow?: Transition[] };

export type ScreenRender = { batches: number; tree: PhoenixNode | null };

const screens = new Map<string, Promise<CapturedScreen>>();

export function capturedScreen(name: string): Promise<CapturedScreen> {
	let loading = screens.get(name);
	if (!loading) {
		loading = fetch(`/screens/${name}.json`).then((response) => {
			if (!response.ok) throw new Error(`Failed to load the captured screen ${name}: ${response.status}`);
			return response.json() as Promise<CapturedScreen>;
		});
		loading.catch(() => screens.delete(name));
		screens.set(name, loading);
	}
	return loading;
}

export type ScreenOptions = { through: number; theme: string; emoji: string };

export type DiscordSeed = { me: string; guild: string; users: number; messages: number; channels: number };

const seeded = new Map<string, Promise<DiscordSeed>>();

export function seedDiscord(name: string, screen: CapturedScreen, through: number): Promise<DiscordSeed> {
	const key = `${name}:${through}`;
	let seeding = seeded.get(key);
	if (!seeding) {
		seeding = previewEngine().then((engine) => engine.tool<DiscordSeed>("discord_seed", JSON.stringify({ properties: screen.properties, batches: screen.batches, through })));
		seeded.clear();
		seeded.set(key, seeding);
	}
	return seeding;
}

export async function screenRender(screen: CapturedScreen, { through, theme, emoji }: ScreenOptions): Promise<ScreenRender> {
	const engine = pluginsLoaded ? await previewEngine() : await createPluto(await previewModule(), () => {});
	return engine.tool<ScreenRender>("screen_render", JSON.stringify({ properties: screen.properties, batches: screen.batches, through, theme, emoji }));
}

export type PluginFile = { name: string; text?: string; bytes?: Uint8Array };

export type LoadedPlugin = { id: string; name?: string; version?: string; enabled?: boolean; running?: boolean; failed?: boolean };

export type HostEvent = { platform: string; arguments: unknown[] } | { log: number; category: string; message: string };

type Pumped = { updated: boolean; events: HostEvent[] };

const pluginLog = new Set<(line: string) => void>();
const hostEvents = new Set<(event: HostEvent) => void>();
const pluginUpdates = new Set<() => void>();
let pumping: number | undefined;
let pluginsLoaded = false;

function folder(parent: Directory, name: string): Directory {
	const existing = parent.contents.get(name);
	if (existing instanceof Directory) return existing;
	const created = new Directory(new Map());
	parent.contents.set(name, created);
	return created;
}

function write(path: string, data: Uint8Array) {
	const parts = path.split("/").filter(Boolean);
	const name = parts.pop();
	if (!name) return;
	const parent = parts.reduce(folder, files);
	parent.contents.set(name, new File(data));
}

function pump(engine: Pluto) {
	if (pumping !== undefined) return;
	pumping = window.setInterval(() => deliver(engine.tool<Pumped>("plugins_pump", "{}")), PUMP_MS);
}

function deliver(pumped: Pumped) {
	for (const event of pumped.events) hostEvents.forEach((listener) => listener(event));
	if (pumped.updated) pluginUpdates.forEach((listener) => listener());
}

export async function loadPlugins(plugins: PluginFile[]): Promise<LoadedPlugin[]> {
	const engine = await previewEngine();
	files.contents.delete(ROOT);
	const encoder = new TextEncoder();
	write(`${ROOT}/settings.toml`, new Uint8Array());
	for (const file of plugins) write(`${ROOT}/plugins/${file.name}`, file.bytes ?? encoder.encode(file.text ?? ""));
	const started = engine.tool<Pumped & { plugins: LoadedPlugin[] }>("plugins_start", JSON.stringify({ root: `/${ROOT}` }));
	pluginsLoaded = true;
	deliver(started);
	pump(engine);
	return started.plugins;
}

export function onPluginLog(listener: (line: string) => void): () => void {
	pluginLog.add(listener);
	return () => pluginLog.delete(listener);
}

export function onPluginUpdate(listener: () => void): () => void {
	pluginUpdates.add(listener);
	return () => pluginUpdates.delete(listener);
}

export function onHostEvent(listener: (event: HostEvent) => void): () => void {
	hostEvents.add(listener);
	return () => hostEvents.delete(listener);
}
