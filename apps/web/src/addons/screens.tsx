import { createSignal, For, onSettled, Show } from 'solid-js';

import { picturesOf, type Picture } from './pictures';
import type { Addon } from './types';

type ScreensProps = { addon: Addon };

/**
 * Discord with the addon, as the simulated phone drew it.
 * @param props The addon.
 * @returns The pictures in a row, or nothing when there are none.
 */
export function Screens(props: ScreensProps) {
	const [pictures, setPictures] = createSignal<Picture[]>([]);

	onSettled(() => {
		void picturesOf(props.addon).then(setPictures);
	});

	return (
		<Show when={pictures().length > 0}>
			<div class='addon-screens'>
				<For each={pictures()}>
					{(picture) => (
						<figure>
							<img
								src={picture.src}
								alt={`${props.addon.name}: ${picture.title}`}
								width={393}
								height={852}
							/>
							<figcaption>{picture.title}</figcaption>
						</figure>
					)}
				</For>
			</div>
		</Show>
	);
}
