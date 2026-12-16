import { For, createEffect, createMemo } from 'solid-js';

import type { DrawTarget, Drawing, PhoenixFrame, PhoenixNode } from '~/playground/engine/preview';

import { intersect, layerOf, placeLayers, shifted, type Offset } from './gpu-layers';
import { nodeAt, pictureSource } from './phoenix-style';

type GpuVideosProps = {
	tree: PhoenixNode;
	drawing: Drawing;
	offsets: Offset[];
	resting: boolean;
};
type GpuVideoProps = { node: PhoenixNode; frame: PhoenixFrame; seen: boolean };

function GpuVideo(props: GpuVideoProps) {
	let element: HTMLVideoElement | undefined;

	createEffect(
		() => props.seen,
		(seen) => {
			if (seen) {
				element?.play().catch(() => undefined);
			} else {
				element?.pause();
			}
		},
	);

	const place = () => {
		const [x, y, width, height] = props.frame;

		return `width:${width}px;height:${height}px;transform:translate(${x}px,${y}px);visibility:${props.seen ? 'inherit' : 'hidden'}`;
	};

	return (
		<video
			class='phoenix-gpu-video'
			ref={(mounted) => {
				element = mounted;
			}}
			src={pictureSource(props.node)}
			style={place()}
			preload='none'
			loop={props.node.props.loop !== false}
			playsinline
			muted={props.node.props.muted !== false}
		/>
	);
}

/**
 * The videos of a WebGPU-drawn screen, laid behind its canvas and seen through the windows the painter cuts for them.
 * What is drawn over a video covers it there too, and only the videos on screen play.
 * @param props The drawn tree, core's drawing and how far each scroller is scrolled.
 * @returns The videos.
 */
export function GpuVideos(props: GpuVideosProps) {
	const layers = createMemo(() =>
		placeLayers(props.drawing.scrollers, props.offsets, window.devicePixelRatio || 1),
	);
	const videos = createMemo(() =>
		props.drawing.targets.filter(
			({ media, path }) => media && nodeAt(props.tree, path)?.kind === 'player',
		),
	);

	function frameOf({ frame, scroller }: DrawTarget): PhoenixFrame {
		return shifted(frame, layers()[layerOf(scroller)]?.shift ?? [0, 0]);
	}

	function isSeen(target: DrawTarget): boolean {
		const clip = layers()[layerOf(target.scroller)]?.clip ?? null;
		const [, , width, height] = intersect(clip, frameOf(target));

		return width > 0 && height > 0;
	}

	return (
		<div class='phoenix-gpu-videos' aria-hidden='true'>
			<For each={videos()} keyed={(target) => target.path}>
				{(target) => (
					<GpuVideo
						node={nodeAt(props.tree, target().path)!}
						frame={frameOf(target())}
						seen={!props.resting && isSeen(target())}
					/>
				)}
			</For>
		</div>
	);
}
