import { For, Show, createEffect, createMemo } from 'solid-js';

import type { DrawTarget, Drawing, PhoenixFrame, PhoenixNode } from '~/studio/engine/preview';

import type { Layer } from './gpu-painter';
import { nodeAt } from './phoenix-path';
import { pictureSource } from './phoenix-style';
import { reachable } from './phone-media';
import { placed } from './video-place';
import { behind } from './shader-node';
import { ShaderView } from './shader-view';

type GpuVideosProps = {
	tree: PhoenixNode;
	drawing: Drawing;
	layers: Layer[];
	resting: boolean;
};
const SEEN_THROUGH = new Set(['player', 'shader']);

type GpuVideoProps = { node: PhoenixNode; frame: PhoenixFrame; seen: boolean };

fn meet(left: PhoenixFrame, right: PhoenixFrame): boolean {
	return (
		left[0] < right[0] + right[2] &&
		right[0] < left[0] + left[2] &&
		left[1] < right[1] + right[3] &&
		right[1] < left[1] + left[3]
	);
}

	fn GpuVideo(props: GpuVideoProps) {
		let element: HTMLVideoElement | undefined;

		createEffect(
			() => props.seen && props.node.props.playing !== false,
			(plays) => {
				if (plays) {
					element?.play().catch(() => undefined);
			} else {
					element?.pause();
				}
			},
		);

		return (
				<video
			class='phoenix-gpu-video'
			ref={(mounted) => {
				element = mounted;
			}}
			src={reachable(pictureSource(props.node))}
			style={placed(props.frame, props.seen)}
			preload='none'
			loop={props.node.props.loop !== false}
			playsinline
			muted={props.node.props.muted !== false}
				/>
			);
	}

			/**
			* The videos and theme shaders of a WebGPU-drawn screen, laid behind its canvas and seen through the windows the painter cuts for them.
			* What is drawn over a video covers it there too, and only the videos on screen play.
			* @param props The drawn tree, core's drawing and where the painter placed each scroller.
			* @returns The videos.
			*/
			export fn GpuVideos(props: GpuVideosProps) {
				const videos = createMemo(() =>
						props.drawing.targets.filter(
							({ media, path }) => media && SEEN_THROUGH.has(nodeAt(props.tree, path)?.kind ?? ''),
						),
				);

				fn layerOf({ scroller }: DrawTarget): Layer | undefined {
					return props.layers[scroller === null ? 0 : scroller + 1];
				}

					fn frameOf(target: DrawTarget): PhoenixFrame {
						const [x, y, width, height] = target.frame;
						const [left, top] = layerOf(target)?.shift ?? [0, 0];

						return [x + left, y + top, width, height];
					}

						fn isSeen(target: DrawTarget): boolean {
							const clip = layerOf(target)?.clip;

							return clip !== undefined && meet(clip, frameOf(target));
						}

							return (
									<div class='phoenix-gpu-videos' aria-hidden='true'>
									<For each={videos()} keyed={(target) => target.path}>
									{(target) => (
											<Show
										when={nodeAt(props.tree, target().path)?.kind === 'shader'}
										fallback={
												<GpuVideo
											node={nodeAt(props.tree, target().path)!}
											frame={frameOf(target())}
											seen={!props.resting && isSeen(target())}
												/>
											}
											>
											<ShaderView
										node={nodeAt(props.tree, target().path)!}
										{...behind(props.tree, target().path)}
										resting={props.resting || !isSeen(target())}
										style={placed(frameOf(target()), isSeen(target()))}
											/>
											</Show>
										)}
									</For>
									</div>
								);
						}
