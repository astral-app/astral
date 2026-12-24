import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { Show, createSignal } from 'solid-js';

import type { Session } from '~/studio/session';
import type { Workspace } from '~/studio/workspace/workspace';

import { Button } from '~/ui';

type CoEditDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	session: Session;
	workspace: Workspace;
};

type Joining =
	| { state: 'idle' }
	| { state: 'waiting'; code: string }
	| { state: 'connecting' }
	| { state: 'failed'; message: string };

/**
 * Edits an addon's source live with another studio: share a code, or type in the code another studio shows.
 * @param props Whether it's open, how to close it, and the session whose source is shared, and the workspace a joined addon goes into.
 * @returns The dialog.
 */
export function CoEditDialog(props: CoEditDialogProps) {
	const [joining, setJoining] = createSignal<Joining>({ state: 'idle' });
	const [code, setCode] = createSignal('');

	async function connect(work: () => Promise<void>) {
		try {
			await work();
			setJoining({ state: 'idle' });
		} catch (error) {
			setJoining({ state: 'failed', message: (error as Error).message });
		}
	}

	function host() {
		void connect(() =>
			props.session.hostCoEdit(props.workspace.title, (shown) =>
				setJoining({ state: 'waiting', code: shown }),
			),
		);
	}

	function join() {
		setJoining({ state: 'connecting' });
		void connect(() => props.workspace.joinCoEdit(code()));
	}

	function waitingCode() {
		const current = joining();

		return current.state === 'waiting' ? current.code : undefined;
	}

	function note() {
		const current = joining();

		if (current.state === 'failed') {
			return current.message;
		}

		return current.state === 'connecting'
			? 'Connecting…'
			: 'The two studios connect directly; the source never goes through a server. An addon you join opens as its own copy.';
	}

	return (
		<Dialog open={props.open} onOpenChange={props.onOpenChange}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog pair-dialog'>
				<DialogTitle class='ws-dialog-title'>Edit together</DialogTitle>
				<Show
					when={!props.session.coEditing}
					fallback={
						<div class='ws-dialog-actions'>
							<p class='ws-note'>Editing live with another studio.</p>
							<Button
								variant='secondary'
								size='sm'
								onClick={() => props.session.stopCoEdit()}
							>
								Stop
							</Button>
						</div>
					}
				>
					<Show
						when={waitingCode()}
						fallback={
							<>
								<DialogDescription class='ws-dialog-message'>
									Share this addon's source with another studio and edit it at the
									same time.
								</DialogDescription>
								<div class='ws-dialog-actions'>
									<Button variant='primary' size='sm' onClick={host}>
										Share a code
									</Button>
								</div>
								<div class='ws-dialog-actions'>
									<input
										class='pg-input'
										placeholder='Code from the other studio'
										value={code()}
										onInput={(event) => setCode(event.currentTarget.value)}
									/>
									<Button
										variant='secondary'
										size='sm'
										disabled={code().trim().length === 0}
										onClick={join}
									>
										Join
									</Button>
								</div>
								<p class='ws-note'>{note()}</p>
							</>
						}
					>
						{(shown) => (
							<p class='ws-note'>
								Waiting for the other studio to join with code{' '}
								<strong>{shown()}</strong>…
							</p>
						)}
					</Show>
				</Show>
			</DialogContent>
		</Dialog>
	);
}
