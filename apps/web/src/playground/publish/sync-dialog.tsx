import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { Show, createEffect, createSignal } from 'solid-js';

import { slug } from '~/playground/export';
import type { Session } from '~/playground/session';
import type { GithubLink } from '~/playground/workspace/collections';
import type { Workspace } from '~/playground/workspace/workspace';
import { Button, TextField } from '~/ui';

import { forgetGithubToken, githubToken, signInToGithub } from './github-sign-in';
import { GithubError } from './pull-request';
import { syncWithGithub, type SyncChoice } from './repo-sync';

const UNAUTHORIZED = 401;

type SyncDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	session: Session;
	workspace: Workspace;
};

const SUMMARIES = {
	same: 'Already in sync.',
	pull: 'Pulled the repository’s main.lua into the editor.',
	push: 'Pushed main.lua and manifest.toml to the repository.',
	conflict:
		'Both the editor and the repository changed main.lua since the last sync. Keep yours or take theirs.',
};

/**
 * Links the open plugin to a folder in a GitHub repository and syncs `main.lua` both ways.
 * @param props Whether it's open, the session and the workspace.
 * @returns The dialog.
 */
export function SyncDialog(props: SyncDialogProps) {
	const current = () => props.workspace.collections.current;
	const [repository, setRepository] = createSignal('');
	const [branch, setBranch] = createSignal('main');
	const [folder, setFolder] = createSignal('');
	const [busy, setBusy] = createSignal(false);
	const [summary, setSummary] = createSignal('');
	const [conflict, setConflict] = createSignal(false);

	createEffect(
		() => (props.open ? current() : undefined),
		(plugin) => {
			if (!plugin) {
				return;
			}

			setRepository(plugin.github?.repository ?? '');
			setBranch(plugin.github?.branch ?? 'main');
			setFolder(plugin.github?.folder ?? `plugins/${slug(plugin.name)}`);
			setSummary('');
			setConflict(false);
		},
	);

	function link(): GithubLink {
		const linked = current()?.github;
		const same =
			linked?.repository === repository() &&
			linked.branch === branch() &&
			linked.folder === folder();

		return {
			repository: repository(),
			branch: branch(),
			folder: folder(),
			base: same ? linked.base : undefined,
		};
	}

	async function sync(token: string, choice: SyncChoice) {
		const open = props.workspace.collections.open;
		const plugin = current();

		if (!open || !plugin) {
			return;
		}

		setBusy(true);
		setSummary('');

		try {
			const manifest =
				props.session
					.publishFiles(plugin.name, `astral.${slug(plugin.name)}`)
					.find((file) => file.name === 'manifest.toml')?.text ?? '';
			const result = await syncWithGithub({
				token,
				link: link(),
				source: props.session.source,
				manifest,
				choice,
			});

			if (result.step === 'pull') {
				props.workspace.restoreVersion(result.source);
			}

			props.workspace.collections.linkGithub(open, { ...link(), base: result.base });
			setConflict(result.step === 'conflict');
			setSummary(SUMMARIES[result.step]);
		} catch (failure) {
			if (failure instanceof GithubError && failure.status === UNAUTHORIZED) {
				forgetGithubToken();
			}

			setSummary(`Failed to sync: ${(failure as Error).message}`);
		} finally {
			setBusy(false);
		}
	}

	function unlink() {
		const open = props.workspace.collections.open;

		if (open) {
			props.workspace.collections.linkGithub(open, undefined);
			setSummary('Unlinked.');
		}
	}

	return (
		<Dialog open={props.open} onOpenChange={props.onOpenChange}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog'>
				<DialogTitle class='ws-dialog-title'>Sync with GitHub</DialogTitle>
				<DialogDescription class='ws-dialog-message'>
					Keeps main.lua in a repository folder and this plugin the same. Each sync pulls
					or pushes whichever side changed since the last one.
				</DialogDescription>
				<div class='ws-dialog-form'>
					<TextField
						label='Repository'
						value={repository()}
						placeholder='owner/name'
						spellcheck={false}
						onInput={(event) => setRepository(event.currentTarget.value.trim())}
					/>
					<TextField
						label='Branch'
						value={branch()}
						spellcheck={false}
						onInput={(event) => setBranch(event.currentTarget.value.trim())}
					/>
					<TextField
						label='Folder'
						value={folder()}
						spellcheck={false}
						onInput={(event) => setFolder(event.currentTarget.value.trim())}
					/>
					<Show when={summary()}>{(text) => <p class='ws-note'>{text()}</p>}</Show>
					<div class='ws-dialog-actions'>
						<Show when={current()?.github}>
							<Button variant='secondary' size='sm' onClick={unlink}>
								Unlink
							</Button>
						</Show>
						<Show
							when={githubToken()}
							fallback={
								<Button variant='primary' size='sm' onClick={signInToGithub}>
									Sign in with GitHub
								</Button>
							}
						>
							{(token) => (
								<Show
									when={conflict()}
									fallback={
										<Button
											variant='primary'
											size='sm'
											disabled={busy() || !repository() || !branch()}
											onClick={() => void sync(token(), 'auto')}
										>
											{busy() ? 'Syncing…' : 'Sync'}
										</Button>
									}
								>
									<Button
										variant='secondary'
										size='sm'
										disabled={busy()}
										onClick={() => void sync(token(), 'take-theirs')}
									>
										Take theirs
									</Button>
									<Button
										variant='primary'
										size='sm'
										disabled={busy()}
										onClick={() => void sync(token(), 'keep-mine')}
									>
										Keep mine
									</Button>
								</Show>
							)}
						</Show>
					</div>
				</div>
			</DialogContent>
		</Dialog>
	);
}
