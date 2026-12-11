import { For, Show } from 'solid-js';

import { list, type AlertEntry, type ToastEntry } from './report';

export type AlertProps = { entry: AlertEntry; answer: (confirmed: boolean) => void };

export type ToastProps = {
	entry: ToastEntry;
	leaving?: boolean;
	press: (button: number) => void;
	close: () => void;
};

const MARKS: Record<string, string> = { success: '✓', info: 'i', warning: '!', error: '×' };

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

/**
 * A Discord toast: its tone mark, title, content, buttons and progress. Tapping outside a button closes it.
 * @param props The toast, the button handler and the close handler.
 * @returns The toast.
 */
export function Toast(props: ToastProps) {
	const progress = () =>
		typeof props.entry.progress === 'number'
			? Math.max(0, Math.min(1, props.entry.progress))
			: undefined;

	function tap(event: MouseEvent) {
		if (!(event.target as HTMLElement).closest('button')) {
			props.close();
		}
	}

	return (
		<div
			class={['toast', `tone-${props.entry.tone ?? 'plain'}`, { leaving: props.leaving }]}
			role='presentation'
			onClick={tap}
		>
			<div class='toast-icon'>{MARKS[props.entry.tone ?? ''] ?? '★'}</div>
			<div class='toast-text'>
				<div class='toast-title'>{props.entry.title ?? ''}</div>
				<Show when={props.entry.content}>
					<div class='toast-content'>{props.entry.content}</div>
				</Show>
			</div>
			<Show when={list(props.entry.buttons).length > 0}>
				<div class='toast-buttons'>
					<For each={list(props.entry.buttons)} keyed={false}>
						{(button, index) => (
							<button
								class={['toast-button', button().variant ?? 'secondary']}
								type='button'
								onClick={() => props.press(index + 1)}
							>
								{button().content ?? ''}
							</button>
						)}
					</For>
				</div>
			</Show>
			<Show when={progress() !== undefined}>
				<div class='toast-progress' style={{ '--progress': String(progress()) }} />
			</Show>
		</div>
	);
}
