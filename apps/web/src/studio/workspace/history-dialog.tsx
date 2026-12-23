import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Show, createMemo, createSignal } from 'solid-js';

import { diffLines } from '~/studio/engine/tools';
import { Button } from '~/ui';

import type { Version } from './history';
import { listing } from './plugin-files';

type HistoryDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	versions: Version[];
	current: string;
	restore: (version: Version) => void;
};

const TIME = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

/**
 * The open plugin's saved versions, each diffed against the editor, with a way back.
 * @param props Whether it's open, the versions, the current source and how to restore.
 * @returns The dialog.
 */
export function HistoryDialog(props: HistoryDialogProps) {
	const [picked, setPicked] = createSignal(0);
	const version = () => props.versions[picked()];
	const diff = createMemo(() => {
		const chosen = version();

		return chosen ? diffLines(listing(chosen.source, chosen.modules), props.current) : [];
	});
	const counts = createMemo(() => ({
		added: diff().filter((line) => line.change === 'added').length,
		removed: diff().filter((line) => line.change === 'removed').length,
	}));

	return (
		<Dialog open={props.open} onOpenChange={props.onOpenChange}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog history-dialog'>
				<DialogTitle class='ws-dialog-title'>Version history</DialogTitle>
				<Show
					when={props.versions.length > 0}
					fallback={
						<DialogDescription class='ws-dialog-message'>
							Versions are kept as you save, at most one every five minutes. None yet.
						</DialogDescription>
					}
				>
					<div class='history-body'>
						<ol class='history-list'>
							<For each={props.versions}>
								{(entry, index) => (
									<li>
										<button
											type='button'
											class={[
												'history-entry',
												{ active: picked() === index() },
											]}
											onClick={() => setPicked(index())}
										>
											{TIME.format(entry.at)}
										</button>
									</li>
								)}
							</For>
						</ol>
						<div class='history-diff'>
							<p class='history-summary'>
								Changes since this version: +{counts().added} −{counts().removed}
							</p>
							<pre>
								<For each={diff()}>
									{(line) => (
										<div class={`history-line ${line.change}`}>
											{line.change === 'added'
												? '+ '
												: line.change === 'removed'
													? '- '
													: '  '}
											{line.text}
										</div>
									)}
								</For>
							</pre>
						</div>
					</div>
				</Show>
				<div class='ws-dialog-actions'>
					<Button variant='secondary' size='sm' onClick={() => props.onOpenChange(false)}>
						Close
					</Button>
					<Show when={version()}>
						{(chosen) => (
							<Button
								variant='primary'
								size='sm'
								onClick={() => {
									props.restore(chosen());
									props.onOpenChange(false);
								}}
							>
								Restore this version
							</Button>
						)}
					</Show>
				</div>
			</DialogContent>
		</Dialog>
	);
}
