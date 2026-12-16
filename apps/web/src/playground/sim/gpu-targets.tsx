import { For, Show } from 'solid-js';

import type { DrawTarget, PhoenixNode } from '~/playground/engine/preview';

import { visibleChildren } from './phoenix-style';

type GpuTargetsProps = { tree: PhoenixNode; targets: DrawTarget[] };

function nodeAt(tree: PhoenixNode, path: string): PhoenixNode | undefined {
	if (!path) {
		return tree;
	}

	let node: PhoenixNode | undefined = tree;

	for (const step of path.split('.')) {
		node = node && visibleChildren(node)[Number(step)];
	}

	return node;
}

function textProp(node: PhoenixNode | undefined, key: string): string | undefined {
	const value = node?.props[key];

	return typeof value === 'string' ? value : undefined;
}

function placed([x, y, width, height]: DrawTarget['frame']): string {
	return `left:${x}px;top:${y}px;width:${width}px;height:${height}px`;
}

function inputStyle(target: DrawTarget, node: PhoenixNode | undefined): string {
	const size = node?.props.fontSize;
	const font = typeof size === 'number' ? `;font-size:${size}px` : '';
	const color = textProp(node, 'color');

	return `${placed(target.frame)}${font}${color ? `;color:${color}` : ''};--placeholder:${textProp(node, 'placeholderColor') ?? 'currentColor'}`;
}

/**
 * Hit boxes and text fields laid over a WebGPU-drawn screen, carrying the same `data-phoenix-id` the DOM view does,
 * so overlays find presses and typing the same way in both modes.
 * @param props The drawn tree and the targets core reported for it.
 * @returns The targets, absolutely placed over the canvas.
 */
export function GpuTargets(props: GpuTargetsProps) {
	return (
		<For each={props.targets}>
			{(target) => {
				const node = () => nodeAt(props.tree, target.path);

				return (
					<Show
						when={target.input}
						fallback={
							<div
								role='presentation'
								class='phoenix-gpu-target'
								style={placed(target.frame)}
								data-phoenix-id={target.id ?? undefined}
							/>
						}
					>
						<input
							class='phoenix-input phoenix-gpu-target'
							style={inputStyle(target, node())}
							data-phoenix-id={target.id ?? undefined}
							value={textProp(node(), 'value') ?? ''}
							placeholder={textProp(node(), 'placeholder')}
						/>
					</Show>
				);
			}}
		</For>
	);
}
