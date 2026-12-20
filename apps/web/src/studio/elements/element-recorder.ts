import type { ScreenNode } from '~/studio/engine/phone';

/** An element ID Discord laid out, with the IDs of the elements around it. */
export type RecordedElement = {
	id: string;
	kind: string;
	stack: string[];
	seen: number;
	routes: string[];
};

/** A node of the current screen that carries an element ID or holds one that does. */
export type ElementBranch = {
	node: number;
	id: string | undefined;
	kind: string;
	children: ElementBranch[];
};

const MAX_RECORDED = 4000;
const MAX_ROUTES = 6;

/**
 * The element ID a node is laid out under.
 * @param node The node.
 * @returns Its ID, or undefined when Discord gave it none.
 */
export function elementId(node: ScreenNode): string | undefined {
	const id = node.props.accessibilityId;

	return typeof id === 'string' && id.length > 0 ? id : undefined;
}

/**
 * Adds every element ID in a screen to what was recorded before.
 * @param recorded The elements recorded so far, by ID; changed in place.
 * @param tree The screen.
 * @param route The screen's route.
 * @returns Whether anything new was recorded.
 */
export function recordElements(
	recorded: Map<string, RecordedElement>,
	tree: ScreenNode,
	route: string,
): boolean {
	let changed = false;
	const visit = (node: ScreenNode, stack: string[]) => {
		const id = elementId(node);
		const inner = id ? [...stack, id] : stack;

		if (id) {
			const known = recorded.get(id);

			if (known) {
				known.seen += 1;

				if (!known.routes.includes(route) && known.routes.length < MAX_ROUTES) {
					known.routes.push(route);
					changed = true;
				}
			} else if (recorded.size < MAX_RECORDED) {
				recorded.set(id, { id, kind: node.kind, stack, seen: 1, routes: [route] });
				changed = true;
			}
		}

		for (const child of node.children) {
			visit(child, inner);
		}
	};

	visit(tree, []);

	return changed;
}

/**
 * The screen pruned to the nodes that carry an element ID, keeping their nesting.
 * @param tree The screen.
 * @returns The branches under the root.
 */
export function elementBranches(tree: ScreenNode): ElementBranch[] {
	const branches = (node: ScreenNode): ElementBranch[] => {
		const children = node.children.flatMap(branches);
		const id = elementId(node);

		if (!id) {
			return children;
		}

		return [{ node: node.id, id, kind: node.kind, children }];
	};

	return branches(tree);
}

/**
 * The Lua that names an element by its ID stack, for a theme rule or a plugin.
 * @param element The recorded element.
 * @returns The selector text.
 */
export function elementSelector(element: RecordedElement): string {
	return [...element.stack, element.id].join(' > ');
}
