import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { MAIN_FILE } from '~/studio/workspace/plugin-files';
import { Show, createEffect, createSignal } from 'solid-js';

import type { AddonKind } from '~/addons/types';
import { gitBlobId } from '~/studio/engine/tools';
import { slug } from '~/studio/export';
import { CATALOG_FOLDERS } from '~/studio/workspace/addon-files';
import { kindOf, type GithubLink } from '~/studio/workspace/projects';
import type { Workspace } from '~/studio/workspace/workspace';
import { Button, TextField } from '~/ui';

import { forgetGithubToken, githubToken, signInToGithub } from './github-sign-in';
import { GithubError } from './pull-request';
import { syncWithGithub, type PluginManifest, type SyncChoice } from './repo-sync';

const SYNCED_FILES = 2;
const UNAUTHORIZED = 401;

type SyncDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	workspace: Workspace;
};

const SUMMARIES = {
	same: 'Already in sync.',
	pull: 'Pulled the repository’s version into the editor.',
	push: 'Pushed yours to the repository.',
	conflict:
		'Both the editor and the repository changed it since the last sync. Keep yours or take theirs.',
};

function defaultFolder(kind: AddonKind, name: string): string {
	const folder = CATALOG_FOLDERS[kind].split('/').at(-1) ?? '';

	return kind === 'theme' ? folder : `${folder}/${slug(name)}`;
}

/**
 * Links the open addon to a folder in a GitHub repository and syncs its source both ways.
 * @param props Whether it's open, and the workspace.
 * @returns The dialog.
 */
export function SyncDialog(props: SyncDialogProps) {
	const current = () => props.workspace.projects.current;
	const [repository, setRepository] = createSignal('');
	const [branch, setBranch] = createSignal('main');
	const [folder, setFolder] = createSignal('');
	const [busy, setBusy] = createSignal(false);
	const [summary, setSummary] = createSignal('');
	const [conflict, setConflict] = createSignal(false);

	createEffect(
		() => (props.open ? current() : undefined),
		(addon) => {
			if (!addon) {
				return;
			}

			setRepository(addon.github?.repository ?? '');
			setBranch(addon.github?.branch ?? 'main');
			setFolder(addon.github?.folder ?? defaultFolder(kindOf(addon), addon.name));
			setSummary('');
			setConflict(false);
		},
	);

	const extraFiles = () => {
		const { main, files } = props.workspace.built();

		return main === MAIN_FILE && files.length > SYNCED_FILES;
	};

	function link(): GithubLink {
		const linked = current()?.github;
		const same =
			linked?.repository === repository() &&
			linked.branch === branch() &&
			linked.folder === folder();

		return {
			...(same ? linked : {}),
			repository: repository(),
			branch: branch(),
			folder: folder(),
		};
	}

	function builtText(name = props.workspace.built().main): string {
		return props.workspace.built().files.find((file) => file.name === name)?.text ?? '';
	}

	function pluginManifest(renamedFrom?: string): PluginManifest {
		const { title } = props.workspace;

		return {
			...props.workspace.pluginNeeds(),
			text: builtText('manifest.toml'),
			name: renamedFrom && renamedFrom !== title ? title : null,
		};
	}

	async function sync(token: string, choice: SyncChoice) {
		const open = props.workspace.projects.open;

		if (!open) {
			return;
		}

		setBusy(true);
		setSummary('');

		try {
			const { main } = props.workspace.built();
			const linked = link();
			const result = await syncWithGithub({
				token,
				link: linked,
				source: builtText(main),
				main,
				manifest: main === MAIN_FILE ? pluginManifest(linked.name) : undefined,
				choice,
			});

			if (result.step === 'pull') {
				await props.workspace.restoreVersion({ source: result.source });
			}

			if (result.step !== 'conflict') {
				props.workspace.projects.linkGithub(open, {
					...linked,
					base: result.base,
					synced: gitBlobId(builtText()),
					name: props.workspace.title,
				});
			}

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
		const open = props.workspace.projects.open;

		if (open) {
			props.workspace.projects.linkGithub(open, undefined);
			setSummary('Unlinked.');
		}
	}

	return (
		<Dialog open={props.open} onOpenChange={props.onOpenChange}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog'>
				<DialogTitle class='ws-dialog-title'>Sync with GitHub</DialogTitle>
				<DialogDescription class='ws-dialog-message'>
					Keeps {props.workspace.title} and a repository folder the same. Each sync pulls
					or pushes whichever side changed since the last one.
				</DialogDescription>
				<div class='ws-dialog-form'>
					<TextField
						label='Repository'
						value={repository()}
						placeholder='owner/name'
						spellcheck={false}
						onValueChange={(value) => setRepository(value.trim())}
					/>
					<TextField
						label='Branch'
						value={branch()}
						spellcheck={false}
						onValueChange={(value) => setBranch(value.trim())}
					/>
					<TextField
						label='Folder'
						value={folder()}
						spellcheck={false}
						onValueChange={(value) => setFolder(value.trim())}
					/>
					<Show when={extraFiles()}>
						<p class='ws-note'>
							Only main.lua and the manifest are synced. This plugin's other files
							stay in the studio.
						</p>
					</Show>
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
