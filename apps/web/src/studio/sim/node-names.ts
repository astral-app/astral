import type { PhoenixNode } from '~/studio/engine/preview';

const LONGEST_TEXT = 32;

function wordsOf({ props }: PhoenixNode): string {
	const spans = Array.isArray(props.spans) ? props.spans : [];
	const spoken = spans
		.map((span) =>
			span !== null && typeof span === 'object' && !Array.isArray(span) ? span.text : '',
		)
		.filter((text) => typeof text === 'string')
		.join('');
	const text = [props.text, spoken, props.accessibilityLabel].find(
		(value) => typeof value === 'string' && value.trim() !== '',
	);

	return typeof text === 'string' ? text.trim() : '';
}

function ownName(node: PhoenixNode): string | undefined {
	const { accessibilityId, uri } = node.props;

	if (typeof accessibilityId === 'string' && accessibilityId !== '') {
		return accessibilityId;
	}

	const words = wordsOf(node);

	if (words) {
		return `“${words.length > LONGEST_TEXT ? `${words.slice(0, LONGEST_TEXT)}…` : words}”`;
	}

	return typeof uri === 'string' && uri.startsWith('res://')
		? uri.slice('res://'.length)
		: undefined;
}

/**
 * Names a node of a drawn tree the way a person would find it: by its id, its text or its icon, or by its
 * kind and the closest named node that holds it.
 * @param tree The drawn tree.
 * @param path The node's path, empty for the root.
 * @returns The name.
 */
export function nodeName(tree: PhoenixNode, path: string): string {
	const steps = path === '' ? [] : path.split('.').map(Number);
	let node = tree;
	let holder: string | undefined;

	for (const step of steps) {
		const child = node.children[step];

		if (!child) {
			break;
		}

		holder = ownName(node) ?? holder;
		node = child;
	}

	const name = ownName(node);

	if (name) {
		return `${node.kind} ${name}`;
	}

	if (holder) {
		return `${node.kind} in ${holder}`;
	}

	return path === '' ? 'the whole screen' : `${node.kind} near the top`;
}
