import { engine } from '~/playground/engine/engine';

// A node's field values are whatever its controls hold: code, text, numbers or booleans.
// oxlint-disable-next-line oxc-config/no-unsafe-dictionary-type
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

export type Control = {
	type: 'code' | 'text' | 'number' | 'boolean' | 'select';
	default: unknown;
	options?: string[];
	rerender?: boolean;
};
export type Pin = { name: string; label: string; kind: 'exec' | 'any'; control?: Control };
export type Field = { name: string; label: string; control: Control };
export type Spec = {
	title: string;
	color: string;
	/** `statement`, `data`, `root` or a role the engine adds later. */
	role: string;
	note?: string;
	fields: Field[];
	inputs: Pin[];
	outputs: Pin[];
};
export type PaletteItem = { label: string; description: string; type: string; values: Values };
export type Category = { name: string; items: PaletteItem[] };

export const EMPTY_LAYOUT: Layout = { version: 1, positions: {} };

/**
 * Tells the blueprint engine which SDK functions exist and their parameters.
 * @param api Each function's path and parameter names.
 */
export function setApi(api: Record<string, string[]>) {
	engine.tool('blueprint_api', JSON.stringify(api));
}

/**
 * Turns source into a node graph.
 * @param source The plugin source.
 * @param layout Saved node positions.
 * @returns The graph.
 */
export function toGraph(source: string, layout: Layout): Graph {
	return engine.tool<Graph>('blueprint_graph', JSON.stringify({ source, layout }));
}

/**
 * Updates a graph after its source changed, keeping node positions.
 * @param graph The current graph.
 * @param source The new source.
 * @returns The updated graph.
 */
export function refresh(graph: Graph, source: string): Graph {
	return engine.tool<Graph>('blueprint_refresh', JSON.stringify({ graph, source }));
}

/**
 * Writes a graph back as source.
 * @param graph The graph.
 * @param source The source it came from, for untouched code.
 * @returns The new source.
 */
export function toLua(graph: Graph, source: string): string {
	return engine.tool<string>('blueprint_lua', JSON.stringify({ graph, source }));
}

/**
 * The positions of a graph's nodes.
 * @param graph The graph.
 * @returns Its layout.
 */
export function layoutOf(graph: Graph): Layout {
	return engine.tool<Layout>('blueprint_layout', JSON.stringify(graph));
}

/**
 * Describes how a node looks: title, colour, fields and pins.
 * @param type The node type.
 * @param values Its field values.
 * @param calleeLinked Whether its callee pin has a wire.
 * @returns The spec.
 */
export function specOf(type: string, values: Values, calleeLinked: boolean): Spec {
	return engine.tool<Spec>(
		'blueprint_spec',
		JSON.stringify({ type, values, callee_linked: calleeLinked }),
	);
}

/**
 * The nodes a user can add, by category.
 * @returns The categories.
 */
export function palette(): Category[] {
	return engine.tool<Category[]>('blueprint_palette', 'null');
}
