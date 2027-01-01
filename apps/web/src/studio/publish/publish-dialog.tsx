import {
	Dialog,
	DialogBackdrop,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Show, createEffect, createMemo, createSignal, untrack } from 'solid-js';
import { bundleProblems, manifestProblems } from '~/studio/engine/tools';

import type { Studio } from '~/studio/studio';
import { addonId, CATALOG_FOLDERS, folderName, textIn } from '~/studio/workspace/addon-files';
import type { Workspace } from '~/studio/workspace/workspace';
import type { PartKind } from '~/studio/builders/bundle-parts';
import { flashProblem } from '~/studio/builders/flash-check';
import { shaderRefusal } from '~/studio/builders/phone-shader';
import { kindEntry } from '~/studio/projects/kinds';
import { TEST_FILE, testStore } from '~/studio/testing/test-store';
import { inForm, linkForm } from '~/addons/astral-link';
import { AddonCard } from '~/addons/card';
import type { Addon } from '~/addons/types';
import { download, slug, zip } from '~/studio/export';
import {
	DEFAULT_DESCRIPTION,
	FIRST_VERSION,
	STUDIO_AUTHOR,
} from '~/studio/workspace/plugin-details';
import { PLUGIN_ICONS } from '~/studio/projects/plugin-icons';
import '~/addons/addons.css';
import { Button, TextField } from '~/ui';

import { LiveContainerChoice } from './live-container-choice';
import { GithubError, openPullRequest, uploadPage, type PublishFile } from './pull-request';
import { forgetGithubToken, githubToken, signInToGithub } from './github-sign-in';
import {
	createSigningPasskey,
	repositoryLink,
	type SigningPasskey,
	signFolder,
	signIndex,
	signingPasskey,
	unlockSigningKey,
} from './passkey-signing';

const CATALOG = 'astral-app/astral';
const CATALOG_ROOT = 'packages/addons/';

function folderIn(repository: string, folder: string): string {
	if (repository === CATALOG) {
		return folder.startsWith(CATALOG_ROOT) ? folder : `${CATALOG_ROOT}${folder}`;
	}

	return folder.startsWith(CATALOG_ROOT) ? folder.slice(CATALOG_ROOT.length) : folder;
}

type PublishDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	/** Opens the list of everything to check before publishing. */
	check: () => void;
	studio: Studio;
	workspace: Workspace;
};

type Outcome = { pull?: string; refused?: string };

/**
 * Publishes the open addon: signs in to GitHub, then opens a pull request to astral's catalog or another repository.
 * @param props Whether it's open, the studio and the workspace.
 * @returns The dialog.
 */
export function PublishDialog(props: PublishDialogProps) {
	const [repository, setRepository] = createSignal(CATALOG);
	const kind = () => props.studio.mode;
	const name = () => props.workspace.title;
	const details = () => (kind() === 'plugin' ? props.workspace.details : {});
	const [id, setId] = createSignal(() => textIn(details().id) || addonId(kind(), name()));
	const [folder, setFolder] = createSignal(() =>
		kind() === 'theme'
			? CATALOG_FOLDERS.theme
			: `${CATALOG_FOLDERS[kind()]}/${folderName(id(), name())}`,
	);
	const [description, setDescription] = createSignal(() => {
		const mode = kind();

		return mode === 'plugin'
			? textIn(details().description) || DEFAULT_DESCRIPTION
			: props.studio.addon(mode).description;
	});
	const built = () => props.workspace.built({ id: id(), description: description() });
	const version = () => {
		const mode = kind();

		return mode === 'plugin'
			? textIn(details().version) || FIRST_VERSION
			: props.studio.addon(mode).version;
	};
	const uncredited = () => props.workspace.authors.includes(STUDIO_AUTHOR);
	const listing = (): Addon => ({
		id: id(),
		kind: kind(),
		name: name(),
		description: description(),
		version: version(),
		icon: PLUGIN_ICONS[textIn(details().icon)],
		parts: Object.keys(props.studio.bundle.parts) as PartKind[],
		authors: props.workspace.authors,
		platforms: ['ios', 'android'],
		size: 0,
		source: '',
		releases: [],
		permissions: [],
		settings: [],
	});
	const problems = createMemo(() => {
		if (!props.open) {
			return [];
		}

		const { files: own, id: folderName, main } = built();
		const manifestFile = main === 'main.lua' ? 'manifest.toml' : main;
		const text = own.find((file) => file.name === manifestFile)?.text ?? '';
		const place = kind() === 'theme' ? folderName : (folder().split('/').at(-1) ?? '');

		return kind() === 'bundle'
			? [
					...new Set([
						...manifestProblems('bundle', place, text),
						...bundleProblems(id(), own),
					]),
				]
			: manifestProblems(kind(), place, text);
	});
	const problemsAbout = (field: string) =>
		problems()
			.filter((problem) => problem.startsWith(field))
			.join(' · ');
	const otherProblems = () => problems().filter((problem) => !/^(description|id) /.test(problem));
	const [refusal, setRefusal] = createSignal<string>();
	const [checking, setChecking] = createSignal(false);

	async function checkShader(own: ReturnType<typeof built>['files']) {
		setRefusal(undefined);
		setChecking(true);

		try {
			setRefusal((await shaderRefusal(own)) ?? (await flashProblem(own)));
		} finally {
			setChecking(false);
		}
	}

	createEffect(
		() => props.open && (kind() === 'shader' || kind() === 'bundle'),
		(holdsShader) => {
			if (holdsShader) {
				void checkShader(untrack(built).files);
			}
		},
	);
	const [busy, setBusy] = createSignal(false);
	const [outcome, setOutcome] = createSignal<Outcome>({});
	const [passkey, setPasskey] = createSignal<SigningPasskey | undefined>(signingPasskey());
	const ownRepository = () => repository() !== CATALOG;
	const section = () => CATALOG_FOLDERS[kind()].split('/').at(-1) ?? 'plugins';

	function changeRepository(value: string) {
		setRepository(value);
		setFolder(folderIn(value, folder()));
	}

	async function makePasskey() {
		try {
			setPasskey(
				await createSigningPasskey(props.workspace.authors[0]?.name ?? 'astral author'),
			);
		} catch (failure) {
			setOutcome({ refused: (failure as Error).message });
		}
	}

	async function signed(token: string, own: PublishFile[]): Promise<PublishFile[]> {
		const stored = passkey();

		if (!ownRepository() || !stored) {
			return own;
		}

		const key = await unlockSigningKey(stored);
		const { main } = built();
		const manifestName = main === 'main.lua' ? 'manifest.toml' : main;
		const manifestFile = own.find((file) => file.path === `${folder()}/${manifestName}`);
		const folderAddon = kind() !== 'theme';
		const signature = folderAddon ? [await signFolder(own, folder(), key)] : [];
		const index = await signIndex({
			token,
			repository: repository(),
			section: section(),
			manifest: manifestFile?.text ?? '',
			base: folderAddon ? `${folder()}/` : (manifestFile?.path ?? ''),
			key,
		});

		return [...own, ...signature, ...index];
	}

	function files(): PublishFile[] {
		const own = built().files.map(({ name: file, ...content }) => ({
			...content,
			path: `${folder()}/${file}`,
		}));
		const addon = props.workspace.projects.open?.addon ?? 'draft';

		return kind() === 'plugin' &&
			testStore.has(addon) &&
			!own.some((file) => file.path === `${folder()}/${TEST_FILE}`)
			? [...own, { path: `${folder()}/${TEST_FILE}`, text: testStore.source(addon) }]
			: own;
	}

	async function publish(token: string) {
		setBusy(true);
		setOutcome({});

		try {
			const pull = await openPullRequest({
				token,
				repository: repository(),
				branch: `add-${slug(name())}-${Date.now().toString(36)}`,
				files: await signed(token, files()),
				title: `feat(${CATALOG_FOLDERS[kind()].split('/').at(-1)}): add ${name()}`,
				body: `Adds ${name()} (\`${id()}\`), published from the astral studio.`,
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
				files().map(({ path, ...content }) => ({
					...content,
					name: path.slice(folder().length + 1),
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
				<DialogTitle class='ws-dialog-title'>Publish {name()}</DialogTitle>
				<DialogDescription class='ws-dialog-message'>
					Opens a pull request with the addon's files. Reviewers merge it into the
					catalog, where astral installs it from.
				</DialogDescription>
				<div class='ws-dialog-form'>
					<TextField
						label='Repository'
						value={repository()}
						spellcheck={false}
						onValueChange={(value) => changeRepository(value.trim())}
					/>
					<TextField
						label='Folder'
						value={folder()}
						spellcheck={false}
						onValueChange={(value) => setFolder(value.trim())}
					/>
					<TextField
						label='Description'
						value={description()}
						invalid={problemsAbout('description') !== ''}
						error={problemsAbout('description')}
						onValueChange={(value) => setDescription(value)}
					/>
					<div class='ws-listing-preview' inert>
						<AddonCard addon={listing()} />
					</div>
					<TextField
						label={`${kindEntry(kind()).label} ID`}
						value={id()}
						invalid={problemsAbout('id ') !== ''}
						error={problemsAbout('id ')}
						spellcheck={false}
						onValueChange={(value) => setId(value.trim())}
					/>
					<Show when={ownRepository()}>
						<Show
							when={passkey()}
							fallback={
								<div class='ws-note'>
									Your own repository is signed with your own key. Make a passkey
									to hold it; the studio then signs the addon and index.toml when
									you publish.
									<Button
										variant='secondary'
										size='sm'
										onClick={() => void makePasskey()}
									>
										Make a signing passkey
									</Button>
								</div>
							}
						>
							{(stored) => (
								<div class='ws-note'>
									Signed with your passkey ({stored().publicKey.slice(0, 12)}…).
									Share this link so people can add the repository:
									<input
										class='ws-link-field'
										readonly
										value={inForm(
											repositoryLink(repository(), stored().publicKey),
											linkForm(),
										)}
										onFocus={(event) => event.currentTarget.select()}
									/>
									<LiveContainerChoice />
								</div>
							)}
						</Show>
					</Show>
					<Show when={uncredited()}>
						<p class='ws-note'>
							Sign in to astral in the sidebar first, so the addon credits you as its
							author.
						</p>
					</Show>
					<Show when={checking()}>
						<p class='ws-note'>Checking the shader…</p>
					</Show>
					<Show when={refusal()}>
						{(problem) => (
							<p class='ws-note' role='alert'>
								{problem()}
							</p>
						)}
					</Show>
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
						<Button variant='secondary' size='sm' onClick={() => props.check()}>
							Check everything first
						</Button>
						<Button
							variant='secondary'
							size='sm'
							disabled={checking() || refusal() !== undefined}
							onClick={uploadInstead}
						>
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
									disabled={
										busy() ||
										checking() ||
										refusal() !== undefined ||
										!repository() ||
										!folder() ||
										!id()
									}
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
