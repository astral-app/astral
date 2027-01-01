import { For, Show, createSignal } from 'solid-js';

import type { PhoneControl } from '~/studio/phone-control';
import { Button } from '~/ui';

type FollowedValuesProps = { control: PhoneControl };

/**
 * Keeps expressions such as `#waiting` on screen with their last values while the phone is used.
 * @param props The phone that runs the addon.
 * @returns The expressions and a field to add one.
 */
export function FollowedValues(props: FollowedValuesProps) {
	const [text, setText] = createSignal('');

	function follow(event: SubmitEvent) {
		event.preventDefault();

		const wanted = text().trim();

		if (wanted) {
			setText('');
			void props.control.follow(wanted, true).catch(() => undefined);
		}
	}

	return (
		<section class='followed-values'>
			<form class='debugger-controls' onSubmit={follow}>
				<input
					class='pg-input'
					aria-label='A value to keep on screen'
					placeholder='#waiting or state.count'
					spellcheck={false}
					value={text()}
					onInput={(event) => setText(event.currentTarget.value)}
				/>
				<Button type='submit' variant='secondary' size='sm' disabled={!text().trim()}>
					Keep on screen
				</Button>
			</form>
			<For each={props.control.values.followed} keyed={(followed) => followed.text}>
				{(followed) => (
					<div class='console-row'>
						<code>{followed().text}</code>
						<code aria-live='polite'>{followed().value}</code>
						<Show when={followed().problem}>
							{(problem) => <span class='console-muted'>{problem()}</span>}
						</Show>
						<Show when={followed().earlier.length > 0}>
							<span class='console-muted'>
								before: {followed().earlier.join(', ')}
							</span>
						</Show>
						<button
							type='button'
							class='debugger-stop'
							aria-label={`Stop showing ${followed().text}`}
							onClick={() =>
								void props.control
									.follow(followed().text, false)
									.catch(() => undefined)
							}
						>
							Remove
						</button>
					</div>
				)}
			</For>
		</section>
	);
}
