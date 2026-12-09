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
