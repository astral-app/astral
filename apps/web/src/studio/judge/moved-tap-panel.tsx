import { For, Show, createEffect, createSignal } from 'solid-js';

import type { Maker } from '~/studio/engine/rust/phone-judge.gen';
import type { Session } from '~/studio/session';
import { Button } from '~/ui';

import { movedTap, setMovedTap } from './button-watch';
import { USUAL_MS, type Button as Drawn, type MovedTap } from './moved-buttons';
import { lineOfByte, lineOfCall } from './source-place';

const PICTURE = { width: 200, height: 120 };

type Shown = { tap: MovedTap; line: number | undefined };

function pictured({ box }: Drawn, { point }: MovedTap) {
	return {
		left: `${box.left - point.x + PICTURE.width / 2}px`,
		top: `${box.top - point.y + PICTURE.height / 2}px`,
		width: `${box.right - box.left}px`,
		height: `${box.bottom - box.top}px`,
	};
}

function Picture(props: { title: string; buttons: Drawn[]; tap: MovedTap; meant: number }) {
	return (
		<figure>
			<div class='moved-picture' aria-hidden='true'>
				<For each={props.buttons}>
					{(button) => (
						<span
							class={{ meant: button.id === props.meant }}
							style={pictured(button, props.tap)}
						>
							{button.name}
						</span>
					)}
				</For>
				<i />
			</div>
			<figcaption>{props.title}</figcaption>
		</figure>
	);
}

/**
 * Finds the part of a changed screen that is the addon's own.
 * @param makers The addons behind what came or changed its height.
 * @param plugin The addon's id.
 * @returns The first of its nodes that has a place in the code, or any other of its nodes.
 */
export function causeOf(makers: Maker[], plugin: string): Maker | undefined {
	const own = makers.filter(({ addon }) => addon === plugin);

	return own.find(({ offset }) => offset !== null) ?? own[0];
}

/**
 * Tells of the last tap that hit a button which the addon had just pushed under the finger.
 * @param props The session and how to jump to a line.
 * @returns The finding, or nothing when no tap went wrong.
 */
export function MovedTapPanel(props: { session: Session; reveal: (line: number) => void }) {
	const [shown, setShown] = createSignal<Shown>();

	createEffect(movedTap, (tap) => {
		if (!tap) {
			setShown(undefined);

			return;
		}

		const { control, source } = props.session;

		void control.phone
			.tool('phone_judge', { command: 'makers', nodes: tap.arrived })
			.then((makers) => {
				const cause = causeOf(makers as Maker[], control.addonId);

				if (cause) {
					const line =
						cause.offset === null
							? lineOfCall(cause.call)
							: lineOfByte(source, cause.offset);

					setShown({ tap, line });
				}
			})
			.catch((error: Error) => console.warn('Failed to find what moved a button:', error));
	});

	return (
		<Show when={shown()}>
			{(found) => (
				<div
					class={['tests-result', { failed: found().tap.late <= USUAL_MS }]}
					role='status'
				>
					<strong>
						Aimed at {found().tap.aimed.name}, hit {found().tap.hit.name}, because this
						arrived {Math.round(found().tap.late)} ms before
					</strong>
					<p class='console-muted'>
						{found().tap.late <= USUAL_MS
							? 'Most people need about a quarter of a second from seeing a button to pressing it, so they cannot stop in time.'
							: 'Slower people cannot stop in time.'}{' '}
						Keep its space free from the start, or ignore taps on {found().tap.hit.name}{' '}
						for a moment after it moved.
					</p>
					<div class='moved-pictures'>
						<Picture
							title='When you aimed'
							buttons={found().tap.before}
							tap={found().tap}
							meant={found().tap.aimed.id}
						/>
						<Picture
							title='When you tapped'
							buttons={found().tap.after}
							tap={found().tap}
							meant={found().tap.hit.id}
						/>
					</div>
					<div class='console-row'>
						<Show when={found().line}>
							{(line) => (
								<Button
									variant='secondary'
									size='sm'
									onClick={() => props.reveal(line())}
								>
									Show line {line()}
								</Button>
							)}
						</Show>
						<Button
							variant='secondary'
							size='sm'
							onClick={() => setMovedTap(undefined)}
						>
							Close
						</Button>
					</div>
				</div>
			)}
		</Show>
	);
}
