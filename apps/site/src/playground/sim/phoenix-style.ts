import type { PhoenixNode } from "../engine/preview.ts";
import { iconSource } from "./icons.svelte.ts";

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

const RESOURCE = /^res:\/\//;

export function isIcon(node: PhoenixNode): boolean {
	if (node.kind !== "image" || typeof node.props.uri !== "string" || !RESOURCE.test(node.props.uri)) return false;
	const source = pictureSource(node);
	return !source || (source.startsWith("/discord-icons/") && typeof node.props.tint === "string");
}

export function iconTint(node: PhoenixNode): string | undefined {
	const tint = node.props.tint;
	if (typeof tint !== "string") return undefined;
	return /^#[0-9a-f]{6}00$/i.test(tint) ? "transparent" : tint;
}

export function pictureSource(node: PhoenixNode): string {
	const source = node.props.uri ?? node.props.src;
	if (typeof source !== "string") return "";
	if (RESOURCE.test(source)) return iconSource(source) ?? "";
	return /^(https?:|data:|blob:|\/)/.test(source) ? source : "";
}

function edges(value: unknown): number[] {
	return Array.isArray(value) && value.length === 4 ? (value as number[]) : [0, 0, 0, 0];
}

function absolute(props: Record<string, unknown>, add: (name: string, value: string | undefined) => void) {
	add("position", "absolute");
	const [left, top, right, bottom] = edges(props.margin);
	const gravity = typeof props.gravity === "string" ? props.gravity : "top|start";
	const fillsWidth = props.width === "fill";
	const fillsHeight = props.height === "fill";
	if (fillsWidth || !gravity.includes("end")) add("left", `${left}px`);
	if (fillsWidth || gravity.includes("end")) add("right", `${right}px`);
	if (fillsHeight || !gravity.includes("bottom")) add("top", `${top}px`);
	if (fillsHeight || gravity.includes("bottom")) add("bottom", `${bottom}px`);
	if (!fillsWidth && /(^|\|)center/.test(gravity) && !gravity.includes("end")) {
		add("left", "50%");
		add("translate", "-50% 0");
	}
}

function transform(props: Record<string, unknown>): string | undefined {
	const parts: string[] = [];
	if (typeof props.translateX === "number" || typeof props.translateY === "number") parts.push(`translate(${Number(props.translateX ?? 0)}px, ${Number(props.translateY ?? 0)}px)`);
	if (typeof props.scaleFactor === "number" && props.scaleFactor !== 1) parts.push(`scale(${props.scaleFactor})`);
	if (typeof props.rotation === "number" && props.rotation !== 0) parts.push(`rotate(${props.rotation}deg)`);
	return parts.length > 0 ? parts.join(" ") : undefined;
}

function corners(props: Record<string, unknown>, add: (name: string, value: string | undefined) => void) {
	const corner = (key: string, css: string) => typeof props[key] === "number" && add(css, `${props[key] as number}px`);
	corner("radiusTopLeft", "border-top-left-radius");
	corner("radiusTopRight", "border-top-right-radius");
	corner("radiusBottomLeft", "border-bottom-left-radius");
	corner("radiusBottomRight", "border-bottom-right-radius");
}

function border(props: Record<string, unknown>, add: (name: string, value: string | undefined) => void) {
	if (typeof props.borderWidth !== "number" || props.borderWidth <= 0) return;
	const line = `${props.borderWidth}px solid ${(props.borderColor as string | undefined) ?? "transparent"}`;
	if (!Array.isArray(props.borderSides)) return add("border", line);
	const [left, top, right, bottom] = props.borderSides as number[];
	if (left) add("border-left", line);
	if (top) add("border-top", line);
	if (right) add("border-right", line);
	if (bottom) add("border-bottom", line);
}

function selfAlignment(props: Record<string, unknown>, add: (name: string, value: string | undefined) => void) {
	if (props.absolute === true || typeof props.gravity !== "string") return;
	const gravity = props.gravity;
	add("justify-self", gravity.includes("end") ? "end" : /(^|\|)center/.test(gravity) ? "center" : "start");
	add("align-self", gravity.includes("bottom") ? "end" : /(^|\|)center/.test(gravity) ? "center" : "start");
}

export function isHidden(node: PhoenixNode): boolean {
	return node.props.hidden === true || node.props.display === "none";
}

export function visibleChildren(node: PhoenixNode): PhoenixNode[] {
	if (node.kind !== "navigator") return node.children;
	const index = typeof node.props.index === "number" ? node.props.index : node.children.length - 1;
	return node.children.slice(index, index + 1);
}

type WireSpan = Omit<Span, "image"> & { image?: { uri?: string; width?: number } | string };

function spanImage(image: WireSpan["image"]): string | undefined {
	const uri = typeof image === "string" ? image : image?.uri;
	return uri?.startsWith("https://") ? uri : undefined;
}

export function spans(node: PhoenixNode): Span[] {
	if (Array.isArray(node.props.spans)) return (node.props.spans as WireSpan[]).map((span) => ({ ...span, image: spanImage(span.image) }));
	const text = node.props.text ?? node.props.value;
	return [{ text: typeof text === "string" ? text : "", monospace: node.props.fontFamily === "monospace" }];
}

export function styleOf(node: PhoenixNode): string {
	const props = node.props;
	const rules: string[] = [];
	const add = (name: string, value: string | undefined) => value !== undefined && rules.push(`${name}:${value}`);
	if (node.kind === "stack" || node.kind === "navigator") add("display", "grid");
	else if (!isText(node)) {
		add("display", "flex");
		add("flex-direction", props.direction === "row" || node.kind === "hscroll" ? "row" : "column");
	}
	if (node.kind === "list" || node.kind === "scroll") add("overflow-y", "auto");
	if (node.kind === "hscroll") add("overflow-x", "auto");
	if (node.kind === "flow") add("flex-wrap", "wrap");
	add("flex-shrink", props.shrink === true ? "1" : "0");
	selfAlignment(props, add);
	add("position", "relative");
	if (props.absolute === true) absolute(props, add);
	if (props.clip === true) add("overflow", "hidden");
	add("min-width", typeof props.minWidth === "number" ? `${props.minWidth}px` : "0");
	add("min-height", typeof props.minHeight === "number" ? `${props.minHeight}px` : "0");
	add("line-height", typeof props.lineHeight === "number" ? `${props.lineHeight}px` : undefined);
	add("gap", typeof props.gap === "number" ? `${props.gap}px` : undefined);
	add("padding", quad(props.padding));
	if (props.absolute !== true) add("margin", quad(props.margin));
	add("justify-content", typeof props.justify === "string" ? JUSTIFY[props.justify] : undefined);
	add("align-items", typeof props.align === "string" ? ALIGN[props.align] : undefined);
	add("flex", typeof props.flex === "number" && props.flex > 0 ? `${props.flex} 1 ${props.flexBasis === "auto" ? "auto" : "0"}` : undefined);
	const [left, top, right, bottom] = edges(props.margin);
	if (props.absolute === true && props.width === "fill") add("width", `calc(100% - ${left + right}px)`);
	else add("width", size(props.width));
	if (props.absolute === true && props.height === "fill") add("height", `calc(100% - ${top + bottom}px)`);
	else add("height", size(props.height));
	if (isPicture(node)) add("object-fit", props.scale === "fit" ? "contain" : props.scale === "stretch" ? "fill" : "cover");
	if (props.worklet === undefined) add("background", (props.background ?? props.bg) as string | undefined);
	const gradient = props.backgroundGradient as { angle?: number; colors?: string[] } | undefined;
	if (gradient?.colors && gradient.colors.length >= 2) add("background", `linear-gradient(${(gradient.angle ?? 0) + 90}deg, ${gradient.colors.join(", ")})`);
	add("border-radius", typeof props.radius === "number" ? `${Math.min(props.radius, 9999)}px` : undefined);
	corners(props, add);
	border(props, add);
	add("transform", transform(props));
	add("z-index", typeof props.zIndex === "number" ? String(props.zIndex) : undefined);
	add("opacity", typeof props.opacity === "number" ? String(props.opacity) : undefined);
	add("font-size", typeof props.fontSize === "number" ? `${props.fontSize}px` : undefined);
	add("font-weight", typeof props.fontWeight === "number" ? String(props.fontWeight) : undefined);
	add("color", props.color as string | undefined);
	if (typeof props.maxLines === "number" && props.maxLines > 0) rules.push("display:-webkit-box", "-webkit-box-orient:vertical", `-webkit-line-clamp:${props.maxLines}`, "overflow:hidden");
	return rules.join(";");
}
