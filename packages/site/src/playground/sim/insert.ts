import { css, list, quad, type InsertSpec } from "./report.ts";

export type Press = (action: string, value?: unknown) => void;

export type Placed =
	| { kind: "single"; spec: InsertSpec }
	| { kind: "group"; style: InsertSpec; frame?: InsertSpec; members: InsertSpec[] };

const AXIS: Record<string, string> = { start: "flex-start", center: "center", end: "flex-end", stretch: "stretch" };
const PLACEHOLDERS = ["player", "lottie", "native", "hscroll"];

export type Leaf = "text" | "image" | "slider" | "placeholder" | null;

export function leafOf(spec: InsertSpec): Leaf {
	if (spec.type === "text") return "text";
	if (spec.type === "image") return "image";
	if (spec.type === "slider") return "slider";
	if (spec.type && PLACEHOLDERS.includes(spec.type)) return "placeholder";
	if (spec.children === undefined && spec.text !== undefined) return "text";
	if (spec.children === undefined && spec.icon !== undefined) return "image";
	return null;
}

export function viewStyle(spec: InsertSpec, row: boolean): string {
	const rules: string[] = ["display:flex", `flex-direction:${row ? "row" : "column"}`];
	if (spec.justify) rules.push(`justify-content:${AXIS[spec.justify] ?? spec.justify}`);
	if (spec.align) rules.push(`align-items:${AXIS[spec.align] ?? spec.align}`);
	const padding = quad(spec.padding);
	if (padding) rules.push(`padding:${padding}`);
	const margin = quad(spec.margin);
	if (margin) rules.push(`margin:${margin}`);
	if (spec.background !== undefined) rules.push(`background:${css(spec.background)}`);
	if (spec.radius !== undefined) rules.push(`border-radius:${spec.radius === "surface" ? "12px" : `${spec.radius}px`}`);
	if (spec.width !== undefined) rules.push(`width:${spec.width}px`);
	if (spec.height !== undefined) rules.push(`height:${spec.height}px`);
	if (spec.fill) rules.push("align-self:stretch");
	if (spec.fill && row) rules.push("width:100%");
	if (spec.fixed) rules.push("flex-shrink:0");
	if (spec.grow) rules.push("flex-grow:1");
	if (spec.pulse) rules.push(`animation:pulse ${spec.pulse}ms ease-in-out ${spec.pulse_delay ?? 0}ms infinite`);
	return rules.join(";");
}

export function textStyle(spec: InsertSpec): string {
	const rules: string[] = [];
	if (spec.color !== undefined) rules.push(`color:${css(spec.color)}`);
	if (spec.size) rules.push(`font-size:${spec.size}px`);
	if (spec.bold) rules.push("font-weight:600");
	if (spec.weight) rules.push(`font-weight:${spec.weight}`);
	if (spec.font === "monospace") rules.push("font-family:var(--mono)");
	if (spec.max_lines) rules.push(`-webkit-line-clamp:${spec.max_lines}`);
	const margin = quad(spec.margin);
	if (margin) rules.push(`margin:${margin}`);
	return rules.join(";");
}

export function placed(specs: InsertSpec[] | undefined): Placed[] {
	const result: Placed[] = [];
	const groups = new Map<string, Extract<Placed, { kind: "group" }>>();
	for (const spec of list(specs)) {
		if (!spec?.group) {
			result.push({ kind: "single", spec });
			continue;
		}
		let group = groups.get(spec.group);
		if (!group) {
			group = { kind: "group", style: spec.group_style ?? {}, frame: spec.group_frame, members: [] };
			groups.set(spec.group, group);
			result.push(group);
		}
		const { group: _group, group_style: _style, group_frame: _frame, ...rest } = spec;
		group.members.push(rest);
	}
	return result;
}
