import './workspace.css';

import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Match, Show, Switch, createMemo, createSignal } from 'solid-js';

import { Button, TextField } from '~/ui';

import type {
	ConfirmDialog,
	DialogRequest,
	Dialogs as DialogQueue,
	NameDialog,
	NoticeDialog,
} from './dialog-state';

type DialogsProps = { dialogs: DialogQueue };
type NameFormProps = { dialogs: DialogQueue; request: NameDialog };

/** The title a request shows. */
function titleOf(request: DialogRequest | undefined): string {
	return request?.title ?? '';
}

/** The request when it's of `kind`. */
function only<Request extends DialogRequest>(
	request: DialogRequest | undefined,
	kind: Request['kind'],
): Request | undefined {
	return request?.kind === kind ? (request as Request) : undefined;
}

/**
 * Asks for a name, and a collection when there's more than one.
 * @param props The queue and the open request.
 * @returns The form.
 */
function NameForm(props: NameFormProps) {
	const [name, setName] = createSignal(() => props.request.value);
	const [collection, setCollection] = createSignal(
		() => props.request.collection ?? props.request.collections?.[0]?.id ?? '',
	);

	function submit(event: SubmitEvent) {
		event.preventDefault();

		if (name().trim()) {
			props.request.resolve({ name: name().trim(), collection: collection() });
		}
	}

	return (
		<form class='ws-dialog-form' onSubmit={submit}>
			<TextField
				class='ws-dialog-name'
				label='Name'
				value={name()}
				spellcheck={false}
				autocomplete='off'
				onInput={(event) => setName(event.currentTarget.value)}
				onFocus={(event) => event.currentTarget.select()}
			/>
			<Show when={(props.request.collections?.length ?? 0) > 1}>
				<label class='ws-field'>
					<span>Collection</span>
					<select
						class='ws-select'
						value={collection()}
						onChange={(event) => setCollection(event.currentTarget.value)}
					>
						<For each={props.request.collections}>
							{(option) => <option value={option.id}>{option.name}</option>}
						</For>
					</select>
				</label>
			</Show>
			<div class='ws-dialog-actions'>
				<Button variant='secondary' size='sm' onClick={() => props.dialogs.dismiss()}>
					Cancel
				</Button>
				<Button variant='primary' size='sm' type='submit' disabled={!name().trim()}>
					{props.request.confirm}
				</Button>
			</div>
		</form>
	);
}

/**
 * The workspace's dialogs: names, confirmations and notices, one at a time.
 * @param props The queue that asks.
 * @returns The dialog.
 */
export function Dialogs(props: DialogsProps) {
	// The last request stays on screen while the dialog animates out.
	const shown = createMemo<DialogRequest | undefined>(
		(previous) => props.dialogs.active ?? previous,
	);
	const named = createMemo(() => only<NameDialog>(shown(), 'name'));
	const confirm = createMemo(() => only<ConfirmDialog>(shown(), 'confirm'));
	const notice = createMemo(() => only<NoticeDialog>(shown(), 'notice'));

	return (
		<Dialog
			open={props.dialogs.active !== null}
			onOpenChange={(open) => {
				if (!open) {
					props.dialogs.dismiss();
				}
			}}
		>
			<DialogBackdrop />
			<DialogContent class='ws-dialog' initialFocus='.ws-dialog-name input'>
				<DialogTitle class='ws-dialog-title'>{titleOf(shown())}</DialogTitle>
				<Switch>
					<Match when={named()}>
						{(active) => <NameForm dialogs={props.dialogs} request={active()} />}
					</Match>
					<Match when={confirm()}>
						{(active) => (
							<>
								<DialogDescription class='ws-dialog-message'>
									{active().message}
								</DialogDescription>
								<div class='ws-dialog-actions'>
									<Button
										variant='secondary'
										size='sm'
										onClick={() => active().resolve(false)}
									>
										Cancel
									</Button>
									<Button
										variant='danger'
										size='sm'
										onClick={() => active().resolve(true)}
									>
										{active().confirm}
									</Button>
								</div>
							</>
						)}
					</Match>
					<Match when={notice()}>
						{(active) => (
							<>
								<DialogDescription class='ws-dialog-message'>
									{active().message}
								</DialogDescription>
								<div class='ws-dialog-actions'>
									<Button
										variant='primary'
										size='sm'
										onClick={() => active().resolve(true)}
									>
										OK
									</Button>
								</div>
							</>
						)}
					</Match>
				</Switch>
			</DialogContent>
		</Dialog>
	);
}
