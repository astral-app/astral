import type { PreviewFile, PreviewMessage, PreviewRequest } from "./preview-worker.ts";

export type PhoenixNode = { kind: string; props: Record<string, unknown>; children: PhoenixNode[] };

export type PreviewKind = "sheet" | "toast" | "insert" | "decoration";

const ROOT = "astral";

type Pending = { resolve: (value: unknown) => void; reject: (error: Error) => void };
type RequestBody = PreviewRequest extends infer Each ? (Each extends PreviewRequest ? Omit<Each, "id"> : never) : never;

const pending = new Map<number, Pending>();
let nextId = 0;
let worker: Worker | undefined;
let starting: Promise<unknown> | undefined;

function previewWorker(): Worker {
	if (worker) return worker;
	const created = new Worker(new URL("./preview-worker.ts", import.meta.url), { type: "module" });
	created.onmessage = (event: MessageEvent<PreviewMessage>) => receive(event.data);
	worker = created;
	return created;
}

function receive(message: PreviewMessage) {
	if ("event" in message) {
		if (message.event === "log") pluginLog.forEach((listener) => listener(message.line));
		else deliver(message.pumped as Pumped);
		return;
	}
	const waiting = pending.get(message.id);
	if (!waiting) return;
	pending.delete(message.id);
	if ("error" in message) waiting.reject(new Error(message.error));
	else waiting.resolve(message.value);
}

function send<T>(body: RequestBody): Promise<T> {
	const id = (nextId += 1);
	const request = { ...body, id } as PreviewRequest;
	return new Promise<T>((resolve, reject) => {
		pending.set(id, { resolve: resolve as (value: unknown) => void, reject });
		previewWorker().postMessage(request);
	});
}

function started(): Promise<unknown> {
	starting ??= send({ kind: "start", url: new URL("preview.wasm", location.href).href });
	starting.catch(() => (starting = undefined));
	return starting;
}

async function tool<T>(name: string, input: string): Promise<T> {
	await started();
	return send<T>({ kind: "tool", name, input });
}

export async function phoenixPreview(kind: PreviewKind, spec: unknown): Promise<PhoenixNode> {
	return tool<PhoenixNode>("phoenix_preview", JSON.stringify({ kind, spec }));
}

export type WireReplay = { batches: number; tree: PhoenixNode | null };

export async function wireReplay(dump: string, through: number): Promise<WireReplay> {
	return tool<WireReplay>("wire_replay", JSON.stringify({ dump, through }));
}

export type WireDifference = { change: "prop" | "added" | "removed"; path: string; name?: string; before?: unknown; after?: unknown; nodes?: number };

export type WireDiff = { differences: WireDifference[]; truncated: boolean };

export async function wireDiff(before: string, beforeThrough: number, after: string, afterThrough: number): Promise<WireDiff> {
	return tool<WireDiff>("wire_diff", JSON.stringify({ before, before_through: beforeThrough, after, after_through: afterThrough }));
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

export function seedDiscord(name: string, screen: CapturedScreen): Promise<DiscordSeed> {
	let seeding = seeded.get(name);
	if (!seeding) {
		seeding = tool<DiscordSeed>("discord_seed", JSON.stringify({ properties: screen.properties, batches: screen.batches, through: screen.batches.length }));
		seeding.catch(() => seeded.delete(name));
		seeded.clear();
		seeded.set(name, seeding);
	}
	return seeding;
}

export async function screenRender(name: string, screen: CapturedScreen, { through, theme, emoji }: ScreenOptions): Promise<ScreenRender> {
	return tool<ScreenRender>("screen_render", JSON.stringify({ name, properties: screen.properties, batches: screen.batches, through, theme, emoji }));
}

export type PluginFile = PreviewFile;

export type LoadedPlugin = { id: string; name?: string; version?: string; enabled?: boolean; running?: boolean; failed?: boolean };

export type HostEvent = { platform: string; arguments: unknown[] } | { log: number; category: string; message: string };

type Pumped = { updated: boolean; events: HostEvent[] };

const pluginLog = new Set<(line: string) => void>();
const hostEvents = new Set<(event: HostEvent) => void>();
const pluginUpdates = new Set<() => void>();

function deliver(pumped: Pumped) {
	for (const event of pumped.events) hostEvents.forEach((listener) => listener(event));
	if (pumped.updated) pluginUpdates.forEach((listener) => listener());
}

export async function loadPlugins(plugins: PluginFile[]): Promise<LoadedPlugin[]> {
	await started();
	const loaded = await send<Pumped & { plugins: LoadedPlugin[] }>({ kind: "plugins", root: ROOT, files: plugins });
	deliver(loaded);
	return loaded.plugins;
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
