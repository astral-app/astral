/** An addon and the call it used, or a theme. */
export type WhySource = { addon: string; way: string };
export type WhyChange = { property: string; from: unknown; to: unknown; by: WhySource[] };
/** A node an addon added, or whose properties differ from what Discord drew. */
export type WhyStep = {
	node: number;
	kind: string;
	identifier: string | null;
	added: boolean;
	by: WhySource[];
	changes: WhyChange[];
};
/** Why a node looks as it does, and the accessibility id an insert or patch would target there. */
export type Why = { target: string | null; placed: PlacedNode | null; steps: WhyStep[] };
/** The table in an addon's code that made a node, by its byte offset, and every node on screen it made. */
export type PlacedNode = { addon: string; offset: number; node: number; nodes: number[] };
