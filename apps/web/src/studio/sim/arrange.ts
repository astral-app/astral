import { createSignal } from 'solid-js';

import type { ScreenNode } from '~/studio/engine/phone';
import type { Want } from '~/studio/place';

type Props = ScreenNode['props'];
type Edges = [number, number, number, number];
type Pack = 'start' | 'middle' | 'end';
export type Handle = 'body' | 'right' | 'bottom' | 'corner';
export type Size = { width: number; height: number };
export type Arranged = { node: number; props: Props };

const MOST_MARGIN = 64;
const MOST_SIZE = 1000;
const TEXT_SIZES = { least: 6, most: 48, usual: 14 };
const ENDS = new Set(['end', 'flex-end', 'flexEnd']);
const STARTS = new Set([undefined, 'start', 'flex-start', 'flexStart']);

const [arranged, setArranged] = createSignal<Arranged | null>(null);

export {
	/** The element being dragged and the properties it has so far. */
	arranged,
	/** Shows an element with other properties until its code is loaded again. */
	setArranged,
};

function withProps(node: ScreenNode, { node: id, props }: Arranged): ScreenNode {
	if (node.id === id) {
		return { ...node, props: { ...node.props, ...props } };
	}

	const children = node.children.map((child) => withProps(child, { node: id, props }));
	const changed = children.some((child, index) => child !== node.children[index]);

	return changed ? { ...node, children } : node;
}

/**
 * A screen as it looks while one of its elements is dragged.
 * @param tree The screen.
 * @returns The screen with the dragged element where it is held.
 */
export function asArranged(tree: ScreenNode): ScreenNode {
	const held = arranged();

	return held ? withProps(tree, held) : tree;
}

/**
 * Finds the node that holds another.
 * @param tree Where to look.
 * @param id The held node.
 * @returns Its parent, or undefined at the top.
 */
export function parentOf(tree: ScreenNode, id: number): ScreenNode | undefined {
	if (tree.children.some((child) => child.id === id)) {
		return tree;
	}

	for (const child of tree.children) {
		const found = parentOf(child, id);

		if (found) {
			return found;
		}
	}

	return undefined;
}

function clamp(value: number, least: number, most: number): number {
	return Math.min(most, Math.max(least, Math.round(value)));
}

/**
 * Reads a margin as Phoenix draws it.
 * @param margin One number for every edge, or left, top, right and bottom.
 * @returns The four edges.
 */
export function edgesOf(margin: unknown): Edges {
	if (typeof margin === 'number') {
		return [margin, margin, margin, margin];
	}

	return Array.isArray(margin) && margin.length === 4
		? (margin.map((edge) => (typeof edge === 'number' ? edge : 0)) as Edges)
		: [0, 0, 0, 0];
}

function packOf(value: unknown): Pack {
	if (typeof value === 'string' && ENDS.has(value)) {
		return 'end';
	}

	return STARTS.has(value as string | undefined) ? 'start' : 'middle';
}

function shift(edges: Edges, leading: number, by: number, pack: Pack) {
	const trailing = leading + 2;

	if (pack !== 'end') {
		edges[leading] = clamp(edges[leading]! + by, -MOST_MARGIN, MOST_MARGIN);
	}

	if (pack !== 'start') {
		edges[trailing] = clamp(edges[trailing]! - by, -MOST_MARGIN, MOST_MARGIN);
	}
}

/**
 * The margin that moves an element by a distance, given how its parent lines its children up.
 * @param margin The element's margin now.
 * @param by The distance in points.
 * @param by.x To the right.
 * @param by.y Down.
 * @param parent The parent's properties.
 * @param isRow Whether the parent lays its children side by side.
 * @returns The new margin.
 */
export function movedMargin(
	margin: unknown,
	by: { x: number; y: number },
	parent: Props | undefined,
	isRow: boolean,
): Edges {
	const edges = edgesOf(margin);
	const along = packOf(parent?.justify);
	const across = packOf(parent?.align);

	if (Math.round(by.x) !== 0) {
		shift(edges, 0, by.x, isRow ? along : across);
	}

	if (Math.round(by.y) !== 0) {
		shift(edges, 1, by.y, isRow ? across : along);
	}

	return edges;
}

/**
 * The handles an element can be resized with.
 * @param node The element.
 * @returns The handles; text grows from its corner alone, and a side that fills its parent has none.
 */
export function handlesOf(node: ScreenNode): Handle[] {
	if (node.kind === 'text') {
		return ['corner'];
	}

	const wide = node.props.width !== 'fill';
	const tall = node.props.height !== 'fill';

	return [
		...(wide ? (['right'] as const) : []),
		...(tall ? (['bottom'] as const) : []),
		...(wide && tall ? (['corner'] as const) : []),
	];
}

/**
 * The properties an element has after a handle was dragged.
 * @param node The element as it was.
 * @param size Its size as it was.
 * @param handle The dragged handle.
 * @param by The distance in points.
 * @param by.x To the right.
 * @param by.y Down.
 * @param parent The element's parent.
 * @returns The changed properties.
 */
export function draggedProps(
	node: ScreenNode,
	size: Size,
	handle: Handle,
	by: { x: number; y: number },
	parent: ScreenNode | undefined,
): Props {
	if (handle === 'body') {
		const isRow = parent?.props.direction === 'row' || parent?.kind === 'hscroll';

		return { margin: movedMargin(node.props.margin, by, parent?.props, isRow) };
	}

	if (node.kind === 'text') {
		const now =
			typeof node.props.fontSize === 'number' ? node.props.fontSize : TEXT_SIZES.usual;
		const grown = now * ((size.height + by.y) / Math.max(1, size.height));

		return { fontSize: clamp(grown, TEXT_SIZES.least, TEXT_SIZES.most) };
	}

	return {
		...(handle === 'bottom' ? {} : { width: clamp(size.width + by.x, 0, MOST_SIZE) }),
		...(handle === 'right' ? {} : { height: clamp(size.height + by.y, 0, MOST_SIZE) }),
	};
}

/**
 * What to write into the code for an element's new properties.
 * @param before Its properties before the drag.
 * @param after The changed properties.
 * @returns Only the numbers that differ.
 */
export function wantsOf(before: Props, after: Props): Want[] {
	const margin = edgesOf(before.margin);
	const edges = after.margin === undefined ? margin : edgesOf(after.margin);
	const sizes = [
		{ prop: 'width', field: 'width' },
		{ prop: 'height', field: 'height' },
		{ prop: 'fontSize', field: 'size' },
	] as const;

	return [
		...edges.flatMap((value, edge): Want[] =>
			value === margin[edge] ? [] : [{ kind: 'edge', edge, value }],
		),
		...sizes.flatMap(({ prop, field }): Want[] => {
			const value = after[prop];

			return typeof value === 'number' && value !== before[prop]
				? [{ kind: 'number', field, value }]
				: [];
		}),
	];
}
