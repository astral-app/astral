import type { PhoenixNode } from '~/playground/engine/preview';
import type { JsonObject } from '~/server/sync';

import defaults from './phoenix-defaults.toml';

function isObject(value: unknown): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

const KIND_DEFAULTS = new Map(
	Object.entries(defaults).flatMap(([kind, props]) =>
		isObject(props) ? [[kind, props] as const] : [],
	),
);

/**
 * Fills the props a node leaves out with the values every captured Discord node of its kind carries.
 * @param node The tree core built.
 * @returns The tree with each kind's captured defaults under its own props.
 */
export function withKindDefaults(node: PhoenixNode): PhoenixNode {
	const fallback = KIND_DEFAULTS.get(node.kind);
	const children = node.children.map(withKindDefaults);

	return { ...node, props: fallback ? { ...fallback, ...node.props } : node.props, children };
}
