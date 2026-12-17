import type { SyncStep, syncPlan } from '~/playground/engine/tools';
import type { GithubLink } from '~/playground/workspace/projects';

import { client, GithubError } from './pull-request';

type Github = ReturnType<typeof client>;

type Contents = { sha: string; content: string };

type Written = { content: { sha: string } };

type RemoteFile = { sha: string; text: string };

export type SyncChoice = 'auto' | 'keep-mine' | 'take-theirs';

export type SyncOptions = {
	token: string;
	link: GithubLink;
	source: string;
	main: string;
	manifest?: string;
	choice?: SyncChoice;
	request?: typeof fetch;
	plan?: typeof syncPlan;
};

export type SyncResult = { step: SyncStep; source: string; base?: string };

const MANIFEST_FILE = 'manifest.toml';
const NOT_FOUND = 404;

function filePath(link: GithubLink, name: string): string {
	const folder = link.folder.replace(/^\/+|\/+$/g, '');

	return folder ? `${folder}/${name}` : name;
}

function decoded(content: string): string {
	const binary = atob(content.replace(/\s/g, ''));

	return new TextDecoder().decode(
		Uint8Array.from(binary, (character) => character.charCodeAt(0)),
	);
}

function encoded(text: string): string {
	return btoa(
		Array.from(new TextEncoder().encode(text), (byte) => String.fromCharCode(byte)).join(''),
	);
}

async function remoteFile(
	github: Github,
	link: GithubLink,
	name: string,
): Promise<RemoteFile | undefined> {
	const path = filePath(link, name);

	try {
		const file = await github<Contents>(
			'GET',
			`/repos/${link.repository}/contents/${path}?ref=${encodeURIComponent(link.branch)}`,
		);

		return { sha: file.sha, text: decoded(file.content) };
	} catch (failure) {
		if (failure instanceof GithubError && failure.status === NOT_FOUND) {
			return undefined;
		}

		throw failure;
	}
}

async function writeFile(
	github: Github,
	link: GithubLink,
	name: string,
	text: string,
	previous: RemoteFile | undefined,
): Promise<string> {
	const body: Record<string, string> = {
		message: `Update ${filePath(link, name)} from addon studio`,
		content: encoded(text),
		branch: link.branch,
	};

	if (previous) {
		body.sha = previous.sha;
	}

	const written = await github<Written>(
		'PUT',
		`/repos/${link.repository}/contents/${filePath(link, name)}`,
		body,
	);

	return written.content.sha;
}

function chosenStep(planned: SyncStep, choice: SyncChoice): SyncStep {
	if (planned !== 'conflict' || choice === 'auto') {
		return planned;
	}

	return choice === 'keep-mine' ? 'push' : 'pull';
}

/**
 * Syncs a plugin's code or a theme's TOML with a folder in a GitHub repository, pulling or pushing whichever side moved since the last sync.
 * @param options The token, the linked folder, the local source under its file name, a plugin's manifest, and how to settle a conflict.
 * @returns What happened, the source to keep, and the blob id both sides now share.
 */
export async function syncWithGithub(options: SyncOptions): Promise<SyncResult> {
	const github = client(options.token, options.request);
	const { link, source } = options;
	const remote = await remoteFile(github, link, options.main);
	const plan = options.plan ?? (await import('~/playground/engine/tools')).syncPlan;
	const planned = plan({ base: link.base, local: source, remote: remote?.sha });
	const step = chosenStep(planned, options.choice ?? 'auto');

	if (step === 'conflict') {
		return { step, source, base: link.base };
	}

	if (step === 'pull' && remote) {
		return { step, source: remote.text, base: remote.sha };
	}

	if (step === 'same') {
		return { step, source, base: remote?.sha };
	}

	const base = await writeFile(github, link, options.main, source, remote);

	if (options.manifest === undefined) {
		return { step: 'push', source, base };
	}

	const manifest = await remoteFile(github, link, MANIFEST_FILE);

	if (manifest?.text !== options.manifest) {
		await writeFile(github, link, MANIFEST_FILE, options.manifest, manifest);
	}

	return { step: 'push', source, base };
}
