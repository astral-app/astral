import type { PhoenixNode } from '~/studio/engine/preview';

const OPAQUE = /^#[0-9a-f]{6}(ff)?$/i;

/**
 * The numbers a shader node reads.
 * @param node The node.
 * @returns Its uniforms: the clock with the colour count and speed, then the colours.
 */
export function shaderInputs(node: PhoenixNode): number[] {
	const { uniforms } = node.props;

	return Array.isArray(uniforms) ? uniforms.map(Number) : [];
}

/**
 * What lies behind a node whose window shows through the drawn screen.
 * @param tree The drawn tree.
 * @param path The node's path.
 * @returns The nearest solid colour behind it and how strongly its parents let it show.
 */
export function behind(tree: PhoenixNode, path: string): { backdrop: string; opacity: number } {
	const steps = path ? path.split('.') : [];
	let node: PhoenixNode | undefined = tree;
	let backdrop = 'transparent';
	let opacity = 1;

	for (const step of [...steps, undefined]) {
		const { background, opacity: shown } = node?.props ?? {};

		if (typeof background === 'string' && OPAQUE.test(background)) {
			backdrop = background;
		}

		if (typeof shown === 'number') {
			opacity *= shown;
		}

		node = node?.children[Number(step)];
	}

	return { backdrop, opacity };
}
