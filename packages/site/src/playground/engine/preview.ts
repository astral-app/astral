import { createPluto, type Pluto } from "./pluto.ts";

export type PhoenixNode = { kind: string; props: Record<string, unknown>; children: PhoenixNode[] };

export type PreviewKind = "sheet" | "toast" | "insert" | "decoration";

let loading: Promise<Pluto> | undefined;

function previewEngine(): Promise<Pluto> {
	loading ??= WebAssembly.compileStreaming(fetch("preview.wasm")).then((module) => createPluto(module, () => {}));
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
