import { createSignal, onSettled, Show } from 'solid-js';

import { hookLine, screenFraction, type HookMatch, type PickedView } from './mirror-pick';
import type { Session } from './session';

type MirrorViewProps = {
	session: Session;
	height: number;
	reveal: (line: number) => void;
};

type Pick = { view: PickedView; hook: HookMatch | undefined };

function percent(fraction: number): string {
	return `${(fraction * 100).toFixed(3)}%`;
}

/**
 * Shows the paired phone's live screen beside the simulated one; a click picks the real view under it.
 * @param props The session, the height to match the simulated phone and how to show a source line.
 * @returns The mirror.
 */
export function MirrorView(props: MirrorViewProps) {
	let canvas: HTMLCanvasElement | undefined;
	const [pick, setPick] = createSignal<Pick | undefined>();
	const [missed, setMissed] = createSignal(false);

	onSettled(() => {
		const mirror = canvas && props.session.openMirror(canvas);

		return () => mirror?.close();
	});

	async function choose(event: MouseEvent) {
		const point =
			canvas && screenFraction(canvas.getBoundingClientRect(), event.clientX, event.clientY);

		if (!point) {
			return;
		}

		const view = await props.session.viewAt(point.x, point.y).catch(() => undefined);

		const hook = view && hookLine(props.session.source, view.path);

		setMissed(!view);
		setPick(view && { view, hook });

		if (hook) {
			props.reveal(hook.line);
		}
	}

	return (
		<figure class='device-mirror' style={{ height: `${props.height}px` }}>
			<div class='mirror-screen'>
				<canvas
					ref={(element) => (canvas = element)}
					aria-label="The paired phone's screen; click a view to find the code that names it"
					onClick={(event) => void choose(event)}
				/>
				<Show when={pick()}>
					{(shown) => (
						<div
							class='mirror-picked'
							style={{
								left: percent(shown().view.frame[0]),
								top: percent(shown().view.frame[1]),
								width: percent(shown().view.frame[2]),
								height: percent(shown().view.frame[3]),
							}}
						/>
					)}
				</Show>
			</div>
			<figcaption>
				<Show
					when={pick()}
					fallback={missed() ? 'Nothing identifiable is drawn there' : 'Real phone'}
				>
					{(shown) => (
						<>
							<code>
								{shown().view.identifier ?? shown().view.kind ?? 'Unnamed view'}
							</code>
							<Show
								when={shown().hook}
								fallback={
									<span class='mirror-hook'>No line in this addon names it</span>
								}
							>
								{(hook) => (
									<button
										type='button'
										class='mirror-hook'
										onClick={() => props.reveal(hook().line)}
									>
										Line {hook().line}
									</button>
								)}
							</Show>
						</>
					)}
				</Show>
			</figcaption>
		</figure>
	);
}
