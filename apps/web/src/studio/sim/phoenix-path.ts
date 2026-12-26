import type { PhoenixNode } from '~/studio/engine/preview';

/**
 * The path of a child, as Yoga's frames name it.
 * @param parent The parent's path.
 * @param index The child's index among the visible children.
 * @returns The child's path.
 */
export function childPath(parent: string, index: number): string {
	return parent === '' ? `${index}` : `${parent}.${index}`;
}

/**
 * Finds a node by the path Yoga's frames name it by.
 * @param tree The root of the shown tree.
 * @param path The path, empty for the root.
 * @returns The node, if the tree has it.
 */
export function nodeAt(tree: PhoenixNode, path: string): PhoenixNode | undefined {
	if (!path) {
		return tree;
	}

	let node: PhoenixNode | undefined = tree;

	for (const step of path.split('.')) {
		node = node?.children[Number(step)];
	}

	return node;
}
