import { expect, test } from 'bun:test';

import type { PhoenixNode } from '~/studio/engine/preview';
import { behind, shaderInputs } from '~/studio/sim/shader-node';

function node(
	kind: string,
	props: PhoenixNode['props'],
	children: PhoenixNode[] = [],
): PhoenixNode {
	return { kind, props, children };
}

test('a shader shows over the nearest solid colour behind it, as strongly as its parents let it', () => {
	const shader = node('shader', { uniforms: [0, 1, 2, 0] });
	const box = node('view', { opacity: 0.5, background: '#ff000080' }, [shader]);
	const chat = node('view', { background: '#202024ff' }, [node('text', {}), box]);
	const tree = node('view', { background: '#000000ff' }, [chat]);

	expect(behind(tree, '0.1.0')).toEqual({ backdrop: '#202024ff', opacity: 0.5 });
	expect(shaderInputs(shader)).toEqual([0, 1, 2, 0]);
	expect(shaderInputs(chat)).toEqual([]);
});
