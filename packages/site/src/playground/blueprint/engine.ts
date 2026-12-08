import { engine } from "../engine/engine.ts";

export type Values = Record<string, unknown>;

export type GraphNode = {
	id: number;
	type: string;
	key: string;
	x: number;
	y: number;
	values: Values;
	meta?: unknown;
	span?: [number, number];
	origin?: string;
	moved?: boolean;
};

export type End = { node: number; pin: string };
export type Link = { from: End; to: End };
export type Graph = { nodes: GraphNode[]; links: Link[] };
export type Layout = { version: number; positions: Record<string, [number, number]> };

export type Control = { type: "code" | "text" | "number" | "boolean" | "select"; default: unknown; options?: string[]; rerender?: boolean };
export type Pin = { name: string; label: string; kind: "exec" | "any"; control?: Control };
export type Field = { name: string; label: string; control: Control };
export type Spec = { title: string; color: string; role: "statement" | "data" | "root" | string; note?: string; fields: Field[]; inputs: Pin[]; outputs: Pin[] };
export type PaletteItem = { label: string; description: string; type: string; values: Values };
export type Category = { name: string; items: PaletteItem[] };

export const EMPTY_LAYOUT: Layout = { version: 1, positions: {} };

export function setApi(api: Record<string, string[]>) {
	engine.tool("blueprint_api", JSON.stringify(api));
}

export function toGraph(source: string, layout: Layout): Graph {
	return engine.tool<Graph>("blueprint_graph", JSON.stringify({ source, layout }));
}

export function refresh(graph: Graph, source: string): Graph {
	return engine.tool<Graph>("blueprint_refresh", JSON.stringify({ graph, source }));
}

export function toLua(graph: Graph, source: string): string {
	return engine.tool<string>("blueprint_lua", JSON.stringify({ graph, source }));
}

export function layoutOf(graph: Graph): Layout {
	return engine.tool<Layout>("blueprint_layout", JSON.stringify(graph));
}

export function specOf(type: string, values: Values, calleeLinked: boolean): Spec {
	return engine.tool<Spec>("blueprint_spec", JSON.stringify({ type, values, callee_linked: calleeLinked }));
}

export function palette(): Category[] {
	return engine.tool<Category[]>("blueprint_palette", "null");
}
