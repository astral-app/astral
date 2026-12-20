import { onSettled } from 'solid-js';

import type { Session } from './session';

type MirrorViewProps = {
	session: Session;
	height: number;
};

/**
 * Shows the paired phone's live screen beside the simulated one.
 * @param props The session and the height to match the simulated phone.
 * @returns The mirror.
 */
export function MirrorView(props: MirrorViewProps) {
	let canvas: HTMLCanvasElement | undefined;

	onSettled(() => {
		const mirror = canvas && props.session.openMirror(canvas);

		return () => mirror?.close();
	});

	return (
		<figure class='device-mirror' style={{ height: `${props.height}px` }}>
			<canvas ref={(element) => (canvas = element)} aria-label="The paired phone's screen" />
			<figcaption>Real phone</figcaption>
		</figure>
	);
}
