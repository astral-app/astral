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
