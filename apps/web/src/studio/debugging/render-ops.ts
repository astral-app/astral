import type { JsonValue } from '~/server/sync';
import type { Happened, ScreenNode } from '~/studio/engine/phone';

export type DrawnNode = { kind: string; label: string; props: Record<string, string> };

export type RenderOp = {
	op: 'create' | 'update' | 'remove';
	node: number;
	kind: string;
	label: string;
	props: string[];
};

const LABEL_PROPS = ['accessibilityId', 'accessibilityLabel', 'text', 'nativeID'];

function nodeLabel(node: ScreenNode): string {
	const named = LABEL_PROPS.map((name) => node.props[name]).find(
		(value) => typeof value === 'string' && value !== '',
	);

	return typeof named === 'string' ? named.slice(0, 40) : node.kind;
}

function propTexts(props: Record<string, JsonValue>): Record<string, string> {
	return Object.fromEntries(
		Object.entries(props).map(([name, value]) => [name, JSON.stringify(value)]),
	);
}

/**
 * Every node of a drawn tree by id, with its props as text so two frames compare cheaply.
 * @param tree The frame's tree.
 * @returns The nodes by id.
 */
export function drawnNodes(tree: ScreenNode): Map<number, DrawnNode> {
	const nodes = new Map<number, DrawnNode>();
	const waiting = [tree];

	for (let node = waiting.pop(); node; node = waiting.pop()) {
		nodes.set(node.id, {
			kind: node.kind,
			label: nodeLabel(node),
			props: propTexts(node.props),
		});
		waiting.push(...node.children);
	}

	return nodes;
}

function changedProps(before: DrawnNode, after: DrawnNode): string[] {
	const names = new Set([...Object.keys(before.props), ...Object.keys(after.props)]);

	return [...names].filter((name) => before.props[name] !== after.props[name]);
}

/**
 * The operations that turn one drawn frame into the next, as Phoenix's `applyOps` would carry them.
 * @param before The nodes drawn before.
 * @param after The nodes drawn now.
 * @returns Created, updated and removed nodes.
 */
export function renderOps(
	before: Map<number, DrawnNode>,
	after: Map<number, DrawnNode>,
): RenderOp[] {
	const ops: RenderOp[] = [];

	for (const [node, drawn] of after) {
		const old = before.get(node);
		const props = old ? changedProps(old, drawn) : Object.keys(drawn.props);

		if (!old || old.kind !== drawn.kind) {
			ops.push({ op: 'create', node, kind: drawn.kind, label: drawn.label, props });
		} else if (props.length > 0) {
			ops.push({ op: 'update', node, kind: drawn.kind, label: drawn.label, props });
		}
	}

	for (const [node, drawn] of before) {
		if (!after.has(node)) {
			ops.push({ op: 'remove', node, kind: drawn.kind, label: drawn.label, props: [] });
		}
	}

	return ops;
}

/**
 * The nodes an input names, for filtering by node.
 * @param happened The input.
 * @returns Its node ids.
 */
export function inputNodes(happened: Happened): number[] {
	if ('nodes' in happened) {
		return happened.nodes;
	}

	return 'node' in happened ? [happened.node] : [];
}
