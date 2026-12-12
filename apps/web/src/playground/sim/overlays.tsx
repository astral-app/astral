import { For, Show } from 'solid-js';

import { list, type AlertEntry } from './report';

export type AlertProps = { entry: AlertEntry; answer: (confirmed: boolean) => void };

/**
 * A centred iOS alert; with two or more buttons the last one confirms.
 * @param props The alert and the handler its answer goes to.
 * @returns The alert over its backdrop.
 */
export function Alert(props: AlertProps) {
	const buttons = () => list(props.entry.buttons);

	return (
		<div class='backdrop center'>
			<div class='alert'>
				<div class='alert-title'>{props.entry.title ?? ''}</div>
				<Show when={props.entry.message}>
					<div class='alert-message'>{props.entry.message}</div>
				</Show>
				<div class='alert-buttons'>
					<For each={buttons()} keyed={false}>
						{(label, index) => {
							const confirmed = () =>
								index === buttons().length - 1 && buttons().length > 1;

							return (
								<button
									class={[
										'alert-button',
										{ danger: confirmed() && props.entry.danger },
									]}
									type='button'
									onClick={() => props.answer(confirmed())}
								>
									{label()}
								</button>
							);
						}}
					</For>
				</div>
			</div>
		</div>
	);
}
