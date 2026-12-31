import { Popover, PopoverContent, PopoverTrigger } from '@ui-sdk/solid/popover';
import { For, Show, createMemo, createSignal } from 'solid-js';

import { Tooltip } from '~/ui';
import { ClockIcon, RedoIcon, UndoIcon } from '~/ui/icons';

import { createHint } from './commands';
import { KEYS } from './keys';
import type { Undoable } from './edit-history';

const TIME = new Intl.DateTimeFormat(undefined, { timeStyle: 'medium' });

type Point = { label: string; at?: number; back: number };

/**
 * Undo, redo and the list of changes to the open addon, the same for code, the flow and the builders.
 * @param props What was changed.
 * @returns The controls.
 */
export function UndoControls(props: { of: Undoable }) {
	const hint = createHint();
	const [open, setOpen] = createSignal(false);
	const points = createMemo((): Point[] => {
		const { past, future } = props.of.edits();

		return [
			...future.map(({ label, at }, index) => ({ label, at, back: index - future.length })),
			...past.map(({ label, at }, index) => ({ label, at, back: past.length - 1 - index })),
		].sort((first, second) => first.back - second.back);
	});

	return (
		<div class='undo-controls' role='group' aria-label='History'>
			<Tooltip
				class='pg-icon-button'
				label={hint('Undo', KEYS.undo)}
				aria-label='Undo'
				disabled={props.of.edits().past.length === 0}
				onClick={() => props.of.undo()}
			>
				<UndoIcon />
			</Tooltip>
			<Tooltip
				class='pg-icon-button'
				label={hint('Redo', KEYS.redo)}
				aria-label='Redo'
				disabled={props.of.edits().future.length === 0}
				onClick={() => props.of.redo()}
			>
				<RedoIcon />
			</Tooltip>
			<Popover open={open()} onOpenChange={setOpen}>
				<PopoverTrigger class='pg-icon-button' title='Changes' aria-label='Changes'>
					<ClockIcon />
				</PopoverTrigger>
				<PopoverContent class='undo-list' side='bottom' align='end' sideOffset={8}>
					<Show
						when={points().length > 0}
						fallback={<p class='console-muted'>No changes since you opened this.</p>}
					>
						<For each={points()}>
							{(point) => (
								<button
									type='button'
									class='undo-step'
									aria-current={point.back === 0 ? 'step' : undefined}
									data-undone={point.back < 0 ? '' : undefined}
									onClick={() => props.of.travel(point.back)}
								>
									<span>{point.label}</span>
									<time>{TIME.format(point.at)}</time>
								</button>
							)}
						</For>
						<button
							type='button'
							class='undo-step'
							aria-current={props.of.edits().past.length === 0 ? 'step' : undefined}
							onClick={() => props.of.travel(props.of.edits().past.length)}
						>
							<span>As you opened it</span>
						</button>
					</Show>
				</PopoverContent>
			</Popover>
		</div>
	);
}
