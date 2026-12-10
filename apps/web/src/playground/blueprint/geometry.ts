// Pure helpers for the blueprint canvas: pin keys, wire curves, pointer tracking.

export type PinSide = 'in' | 'out';
export type Point = { x: number; y: number };
export type PinOffsets = Record<string, Point>;
export type PinEnd = { node: number; pin: string; kind: string };

const WIRE_BEND = 0.5;
const MIN_BEND = 40;
const PIN_COLORS: Record<string, string> = { exec: 'var(--fg)', any: 'var(--fg-3)' };

/**
 * The key a pin's offset and link state are stored under.
 * @param side Whether the pin takes input or gives output.
 * @param pin The pin's name.
 * @returns The key, like `in:callee`.
 */
export function pinKey(side: PinSide, pin: string): string {
	return `${side}:${pin}`;
}

/**
 * The stroke colour for a wire carrying a pin kind.
 * @param kind The pin kind, `exec` or `any`.
 * @returns A CSS colour.
 */
export function wireColor(kind: string): string {
	return PIN_COLORS[kind] ?? PIN_COLORS.any;
}

/**
 * A horizontal bezier from an output pin to an input pin.
 * @param from The output pin's point.
 * @param to The input pin's point.
 * @returns An SVG path.
 */
export function curve(from: Point, to: Point): string {
	const bend = Math.max(MIN_BEND, Math.abs(to.x - from.x) * WIRE_BEND);

	return `M ${from.x} ${from.y} C ${from.x + bend} ${from.y}, ${to.x - bend} ${to.y}, ${to.x} ${to.y}`;
}

/**
 * Whether two pin kinds can be wired: exec pins only take exec pins.
 * @param from The output pin's kind.
 * @param to The input pin's kind.
 * @returns True when the wire is allowed.
 */
export function compatible(from: string, to: string): boolean {
	return from === 'exec' || to === 'exec' ? from === to : true;
}

/**
 * The centre of an element relative to an ancestor, summed through offset parents so scale doesn't skew it.
 * @param element The element to locate.
 * @param ancestor The box the point is relative to.
 * @returns The element's centre in the ancestor's unscaled space.
 */
export function offsetWithin(element: HTMLElement, ancestor: HTMLElement): Point {
	let x = element.offsetWidth / 2;
	let y = element.offsetHeight / 2;
	let current: HTMLElement | null = element;

	while (current && current !== ancestor) {
		x += current.offsetLeft;
		y += current.offsetTop;
		current = current.offsetParent as HTMLElement | null;
	}

	return { x, y };
}

/**
 * Tracks the pointer across the window until it is released.
 * @param move Called on every pointer move.
 * @param up Called once when the pointer is released.
 */
export function follow(
	move: (event: PointerEvent) => void,
	up: (event: PointerEvent) => void,
): void {
	function stop(event: PointerEvent) {
		window.removeEventListener('pointermove', move);
		window.removeEventListener('pointerup', stop);
		up(event);
	}
	window.addEventListener('pointermove', move);
	window.addEventListener('pointerup', stop);
}
