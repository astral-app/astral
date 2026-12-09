import type { PhoenixNode } from "../engine/preview.ts";

export type Span = { text?: string; color?: string; bold?: boolean; monospace?: boolean; background?: string; image?: string };

const JUSTIFY: Record<string, string> = { start: "flex-start", end: "flex-end", center: "center", between: "space-between", "space-between": "space-between", around: "space-around", "space-around": "space-around", evenly: "space-evenly" };
const ALIGN: Record<string, string> = { start: "flex-start", end: "flex-end", center: "center", stretch: "stretch", baseline: "baseline" };

function quad(value: unknown): string | undefined {
	if (typeof value === "number") return `${value}px`;
	if (!Array.isArray(value) || value.length !== 4) return undefined;
	const [left, top, right, bottom] = value as number[];
	return `${top}px ${right}px ${bottom}px ${left}px`;
}

function size(value: unknown): string | undefined {
	if (value === "fill") return "100%";
	return typeof value === "number" ? `${value}px` : undefined;
}

export function isText(node: PhoenixNode): boolean {
	return node.kind === "text" || node.kind === "input";
}

export function isPicture(node: PhoenixNode): boolean {
	return node.kind === "image" || node.kind === "player";
}

export function pictureSource(node: PhoenixNode): string {
	const source = node.props.uri ?? node.props.src;
	return typeof source === "string" ? source : "";
}

export function spans(node: PhoenixNode): Span[] {
	if (Array.isArray(node.props.spans)) return node.props.spans as Span[];
	const text = node.props.text ?? node.props.value;
	return [{ text: typeof text === "string" ? text : "", monospace: node.props.fontFamily === "monospace" }];
}

export function styleOf(node: PhoenixNode): string {
	const props = node.props;
	const rules: string[] = [];
	const add = (name: string, value: string | undefined) => value !== undefined && rules.push(`${name}:${value}`);
	if (!isText(node)) {
		add("display", "flex");
		add("flex-direction", props.direction === "row" ? "row" : "column");
	}
	add("gap", typeof props.gap === "number" ? `${props.gap}px` : undefined);
	add("padding", quad(props.padding));
	add("margin", quad(props.margin));
	add("justify-content", typeof props.justify === "string" ? JUSTIFY[props.justify] : undefined);
	add("align-items", typeof props.align === "string" ? ALIGN[props.align] : undefined);
	add("flex", typeof props.flex === "number" && props.flex > 0 ? `${props.flex} 1 0` : undefined);
	add("width", size(props.width));
	add("height", size(props.height));
	add("background", (props.background ?? props.bg) as string | undefined);
	const gradient = props.backgroundGradient as { angle?: number; colors?: string[] } | undefined;
	if (gradient?.colors && gradient.colors.length >= 2) add("background", `linear-gradient(${(gradient.angle ?? 0) + 90}deg, ${gradient.colors.join(", ")})`);
	add("border-radius", typeof props.radius === "number" ? `${props.radius}px` : undefined);
	if (typeof props.borderWidth === "number" && props.borderWidth > 0) add("border", `${props.borderWidth}px solid ${(props.borderColor as string | undefined) ?? "transparent"}`);
	add("opacity", typeof props.opacity === "number" ? String(props.opacity) : undefined);
	add("font-size", typeof props.fontSize === "number" ? `${props.fontSize}px` : undefined);
	add("font-weight", typeof props.fontWeight === "number" ? String(props.fontWeight) : undefined);
	add("color", props.color as string | undefined);
	if (typeof props.maxLines === "number" && props.maxLines > 0) rules.push("display:-webkit-box", "-webkit-box-orient:vertical", `-webkit-line-clamp:${props.maxLines}`, "overflow:hidden");
	return rules.join(";");
}
