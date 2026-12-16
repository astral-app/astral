import { For, Match, Switch } from 'solid-js';

import type { DrawTarget, PhoenixNode } from '~/playground/engine/preview';

import { LottieView } from './lottie-view';
import { rememberNode } from './phoenix-inspector';
import { pictureSource, visibleChildren } from './phoenix-style';
import { RiveView } from './rive-view';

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

function mediaStyle(target: DrawTarget): string {
	const [x, y, width, height] = target.bounds;

	return `position:absolute;left:${x - target.frame[0]}px;top:${y - target.frame[1]}px;width:${width}px;height:${height}px`;
}

function GpuMedia(props: { node: PhoenixNode; style: string }) {
	return (
		<Switch>
			<Match when={props.node.kind === 'lottie'}>
				<LottieView
					src={pictureSource(props.node)}
					loop={props.node.props.loop !== false}
					style={props.style}
				/>
			</Match>
			<Match when={props.node.kind === 'rive'}>
				<RiveView props={props.node.props} style={props.style} />
			</Match>
			<Match when={pictureSource(props.node)}>
				{(source) => (
					<video
						class='phoenix-player'
						src={source()}
						style={`${props.style};object-fit:cover`}
						autoplay
						loop={props.node.props.loop !== false}
						playsinline
						muted={props.node.props.muted !== false}
					/>
				)}
			</Match>
		</Switch>
	);
}

/**
 * Hit boxes, text fields and animated views (Lottie, Rive, video) laid over a WebGPU-drawn screen with the same
 * `data-phoenix-id` the DOM view uses, so overlays find presses and typing the same way in both modes.
 * @param props The drawn tree and the targets core reported for it.
 * @returns The targets, absolutely placed over the canvas.
 */
export function GpuTargets(props: GpuTargetsProps) {
	return (
		<For each={props.targets}>
			{(target) => {
				const node = () => nodeAt(props.tree, target.path);
				const id = target.id ?? undefined;
				const remember = (element: Element) => {
					const drawn = node();

					if (drawn) {
						rememberNode(element, drawn);
					}
				};

				return (
					<Switch
						fallback={
							<div
								role='presentation'
								class='phoenix-gpu-target'
								style={placed(target.frame)}
								data-phoenix-id={id}
								ref={remember}
							/>
						}
					>
						<Match when={target.input}>
							<input
								class='phoenix-input phoenix-gpu-target'
								style={inputStyle(target, node())}
								data-phoenix-id={id}
								ref={remember}
								value={textProp(node(), 'value') ?? ''}
								placeholder={textProp(node(), 'placeholder')}
							/>
						</Match>
						<Match when={target.media && node()}>
							{(media) => (
								<div
									class='phoenix-gpu-target phoenix-gpu-media'
									style={placed(target.frame)}
									data-phoenix-id={id}
									ref={remember}
								>
									<GpuMedia node={media()} style={mediaStyle(target)} />
								</div>
							)}
						</Match>
					</Switch>
				);
			}}
		</For>
	);
}
