import type { PhoenixFrame, PhoenixNode } from '~/playground/engine/preview';

const LINE_SPACING = 1.25;
const DEFAULT_SIZE = 16;

export type Field = HTMLInputElement | HTMLTextAreaElement;

/**
 * Whether something on the page is one of the phone's text fields.
 * @param target The element, or what an event came from.
 * @returns True for a field.
 */
export function isField(target: unknown): target is Field {
	return target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;
}

/**
 * Whether a field's text wraps onto more lines.
 * @param node The field's node.
 * @returns True when it does.
 */
export function wraps(node: PhoenixNode | undefined): boolean {
	return node?.props.multiline === true;
}

/**
 * The inner spacing of a field, which keeps a single line in its middle as Discord does.
 * @param node The field's node.
 * @param frame Where the field lies.
 * @returns The CSS declaration, empty without one.
 */
export function fieldPadding(node: PhoenixNode | undefined, frame: PhoenixFrame): string {
	const padding = node?.props.padding;

	if (!Array.isArray(padding)) {
		return '';
	}

	const [left = 0, top = 0, right = 0, bottom = 0] = padding.map(Number);
	const line = Number(node?.props.fontSize ?? DEFAULT_SIZE) * LINE_SPACING;
	const height = frame[3];
	const lead = wraps(node) && height < line * 2 ? Math.max(0, (height - line) / 2) : top;

	return `;padding:${lead}px ${right}px ${wraps(node) ? 0 : bottom}px ${left}px`;
}
