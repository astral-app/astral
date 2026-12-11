import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Show, createMemo, createSignal } from 'solid-js';
import { manifestProblems } from '~/playground/engine/tools';

import { TEST_FILE, testStore } from '~/playground/testing/test-store';
import { AddonCard } from '~/addons/card';
import type { Addon } from '~/addons/types';
import { DEFAULT_DESCRIPTION, STUDIO_AUTHOR, download, slug, zip } from '~/playground/export';
import '~/addons/addons.css';
import type { Session } from '~/playground/session';
import { Button, TextField } from '~/ui';

import { GithubError, openPullRequest, uploadPage, type PublishFile } from './pull-request';
import { forgetGithubToken, githubToken, signInToGithub } from './github-sign-in';

const CATALOG = 'astral-app/astral';
const CATALOG_FOLDER = 'packages/addons/plugins';

type PublishDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	session: Session;
	name: string;
	plugin: string;
};

type Outcome = { pull?: string; refused?: string };

/**
 * Publishes the open plugin: signs in to GitHub, then opens a pull request to astral's catalog or another repository.
 * @param props Whether it's open, the session, and the plugin's name and workspace id.
 * @returns The dialog.
 */
export function PublishDialog(props: PublishDialogProps) {
	const [repository, setRepository] = createSignal(CATALOG);
	const [folder, setFolder] = createSignal(() => `${CATALOG_FOLDER}/${slug(props.name)}`);
	const [id, setId] = createSignal(() => `astral.${slug(props.name)}`);
	const [description, setDescription] = createSignal(DEFAULT_DESCRIPTION);
	const listing = (): Addon => ({
		id: id(),
		kind: 'plugin',
		name: props.name,
		description: description(),
		version: '0.0.1',
		authors: [...props.session.authors, STUDIO_AUTHOR],
		platforms: ['ios', 'android'],
		size: 0,
		source: '',
		releases: [],
		permissions: [],
		settings: [],
	});
	const problems = createMemo(() => {
		const text =
			props.session
				.publishFiles(props.name, id(), description())
				.find((file) => file.name === 'manifest.toml')?.text ?? '';

		return manifestProblems('plugin', folder().split('/').at(-1) ?? '', text);
	});
	const problemsAbout = (field: string) =>
		problems()
			.filter((problem) => problem.startsWith(field))
			.join(' · ');
	const otherProblems = () => problems().filter((problem) => !/^(description|id) /.test(problem));
	const [busy, setBusy] = createSignal(false);
	const [outcome, setOutcome] = createSignal<Outcome>({});

	function files(): PublishFile[] {
		const own = props.session.publishFiles(props.name, id(), description()).map((file) => ({
			path: `${folder()}/${file.name}`,
			text: file.text ?? '',
		}));

		return testStore.has(props.plugin)
			? [...own, { path: `${folder()}/${TEST_FILE}`, text: testStore.source(props.plugin) }]
			: own;
	}

	async function publish(token: string) {
		setBusy(true);
		setOutcome({});

		try {
			const pull = await openPullRequest({
				token,
				repository: repository(),
				branch: `add-${slug(props.name)}-${Date.now().toString(36)}`,
				files: files(),
				title: `feat(plugins): add ${props.name}`,
				body: `Adds ${props.name} (\`${id()}\`), published from the astral studio.`,
			});

			setOutcome({ pull });
		} catch (failure) {
			if (failure instanceof GithubError && failure.status === 401) {
				forgetGithubToken();
			}

			setOutcome({ refused: (failure as Error).message });
		} finally {
			setBusy(false);
		}
	}

	function uploadInstead() {
		download(
			zip(
				files().map((file) => ({
					name: file.path.slice(folder().length + 1),
					text: file.text,
				})),
			),
			`${id()}.zip`,
		);
		window.open(uploadPage(repository(), folder()), '_blank', 'noopener');
	}

	return (
		<Dialog open={props.open} onOpenChange={props.onOpenChange}>
			<DialogBackdrop />
			<DialogContent class='ws-dialog'>
				<DialogTitle class='ws-dialog-title'>Publish {props.name}</DialogTitle>
				<DialogDescription class='ws-dialog-message'>
					Opens a pull request with manifest.toml, main.lua and your test. Reviewers merge
					it into the catalog, where astral installs it from.
				</DialogDescription>
				<div class='ws-dialog-form'>
					<TextField
						label='Repository'
						value={repository()}
						spellcheck={false}
						onInput={(event) => setRepository(event.currentTarget.value.trim())}
					/>
					<TextField
						label='Folder'
						value={folder()}
						spellcheck={false}
						onInput={(event) => setFolder(event.currentTarget.value.trim())}
					/>
					<TextField
						label='Description'
						value={description()}
						invalid={problemsAbout('description') !== ''}
						error={problemsAbout('description')}
						onInput={(event) => setDescription(event.currentTarget.value)}
					/>
					<div class='ws-listing-preview' inert>
						<AddonCard addon={listing()} />
					</div>
					<TextField
						label='Plugin ID'
						value={id()}
						invalid={problemsAbout('id ') !== ''}
						error={problemsAbout('id ')}
						spellcheck={false}
						onInput={(event) => setId(event.currentTarget.value.trim())}
					/>
					<For each={otherProblems()}>
						{(problem) => <p class='ws-note'>{problem}</p>}
					</For>
					<Show when={outcome().pull}>
						{(pull) => (
							<a class='ws-link' href={pull()} target='_blank' rel='noopener'>
								Pull request opened: {pull()}
							</a>
						)}
					</Show>
					<Show when={outcome().refused}>
						{(refused) => (
							<p class='ws-note'>
								{refused()}. Download the folder and upload it on GitHub instead.
							</p>
						)}
					</Show>
					<div class='ws-dialog-actions'>
						<Button variant='secondary' size='sm' onClick={uploadInstead}>
							Upload on GitHub
						</Button>
						<Show
							when={githubToken()}
							fallback={
								<Button variant='primary' size='sm' onClick={signInToGithub}>
									Sign in with GitHub
								</Button>
							}
						>
							{(token) => (
								<Button
									variant='primary'
									size='sm'
									disabled={busy() || !repository() || !folder() || !id()}
									onClick={() => void publish(token())}
								>
									{busy() ? 'Publishing…' : 'Open pull request'}
								</Button>
							)}
						</Show>
					</div>
				</div>
			</DialogContent>
		</Dialog>
	);
}
