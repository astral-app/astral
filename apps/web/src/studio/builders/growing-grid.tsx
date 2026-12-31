import { For, Show, createEffect, createSignal } from 'solid-js';
import type { JSX } from '@solidjs/web';

export type GrowingGridProps = {
	class: string;
	names: readonly string[];
	/** How many cells are drawn at first, and how many more each time the end comes close. */
	step: number;
	children: (name: string) => JSX.Element;
};

const NEAR_THE_END = '800px';

/**
 * A grid of any length that draws more cells as you scroll towards its end.
 * @param props The grid's class, its names, how many cells to add at a time, and how to draw one.
 * @returns The grid and, while some cells are missing, how many are drawn.
 */
export function GrowingGrid(props: GrowingGridProps) {
	const [drawn, setDrawn] = createSignal(props.step);
	const [end, setEnd] = createSignal<HTMLElement>();

	createEffect(
		() => ({ element: end(), drawn: drawn() }),
		({ element }) => {
			if (!element) {
				return undefined;
			}

			const watcher = new IntersectionObserver(
				([entry]) => {
					if (entry?.isIntersecting) {
						setDrawn((count) => count + props.step);
					}
				},
				{ root: element.closest('.builder'), rootMargin: NEAR_THE_END },
			);

			watcher.observe(element);

			return () => watcher.disconnect();
		},
	);

	return (
		<>
			<div class={props.class}>
				<For each={props.names.slice(0, drawn())}>{(name) => props.children(name)}</For>
			</div>
			<Show when={props.names.length > drawn()}>
				<p class='builder-meta' ref={setEnd}>
					Showing {drawn()} of {props.names.length}
				</p>
			</Show>
		</>
	);
}
