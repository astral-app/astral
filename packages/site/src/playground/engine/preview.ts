import { createPluto, type Pluto } from "./pluto.ts";

export type PhoenixNode = { kind: string; props: Record<string, unknown>; children: PhoenixNode[] };

export type PreviewKind = "sheet" | "toast" | "insert" | "decoration";

let compiling: Promise<WebAssembly.Module> | undefined;
let loading: Promise<Pluto> | undefined;

function previewModule(): Promise<WebAssembly.Module> {
	compiling ??= WebAssembly.compileStreaming(fetch("preview.wasm"));
	compiling.catch(() => (compiling = undefined));
	return compiling;
}

function previewEngine(): Promise<Pluto> {
	loading ??= previewModule().then((module) => createPluto(module, () => {}));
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

export async function screenRender(screen: CapturedScreen, { through, theme, emoji }: ScreenOptions): Promise<ScreenRender> {
	const engine = await createPluto(await previewModule(), () => {});
	return engine.tool<ScreenRender>("screen_render", JSON.stringify({ properties: screen.properties, batches: screen.batches, through, theme, emoji }));
}
