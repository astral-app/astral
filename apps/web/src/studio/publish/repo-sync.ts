import type { ManifestChange, SyncStep } from '~/studio/engine/tools';
import type { GithubLink } from '~/studio/workspace/projects';

import { client, GithubError } from './pull-request';

type Github = ReturnType<typeof client>;

type Contents = { sha: string; content: string };

type Written = { content: { sha: string } };

type RemoteFile = { sha: string; text: string };

export type SyncChoice = 'auto' | 'keep-mine' | 'take-theirs';

export type SyncTools = Pick<
	typeof import('~/studio/engine/tools'),
	'syncPlan' | 'updatedManifest' | 'updatedTheme'
>;

export type PluginManifest = { text: string } & Omit<ManifestChange, 'manifest'>;

export type SyncOptions = {
	token: string;
	link: GithubLink;
	source: string;
	main: string;
	manifest?: PluginManifest;
	choice?: SyncChoice;
	request?: typeof fetch;
	tools?: SyncTools;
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

async function writeManifest(
	github: Github,
	link: GithubLink,
	{ text, ...change }: PluginManifest,
	tools: SyncTools,
) {
	const theirs = await remoteFile(github, link, MANIFEST_FILE);
	const updated = theirs ? tools.updatedManifest({ ...change, manifest: theirs.text }) : text;

	if (theirs?.text !== updated) {
		await writeFile(github, link, MANIFEST_FILE, updated, theirs);
	}
}

/**
 * Syncs a plugin's code or a theme's TOML with a folder in a GitHub repository, pulling or pushing whichever side moved since the last sync.
 * A push changes only what the studio changed in a manifest or theme that is already there.
 * @param options The token, the linked folder, the local source under its file name, what a plugin's manifest needs, and how to settle a conflict.
 * @returns What happened, the source to keep, and the repository's blob id.
 */
export async function syncWithGithub(options: SyncOptions): Promise<SyncResult> {
	const github = client(options.token, options.request);
	const { link, source, manifest } = options;
	const remote = await remoteFile(github, link, options.main);
	const tools = options.tools ?? (await import('~/studio/engine/tools'));
	const planned = tools.syncPlan({
		base: link.base,
		synced: link.synced,
		local: source,
		remote: remote?.sha,
	});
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

	if (manifest) {
		await writeManifest(github, link, manifest, tools);
	}

	const text = manifest || !remote ? source : tools.updatedTheme(remote.text, source);
	const base = await writeFile(github, link, options.main, text, remote);

	return { step: 'push', source, base };
}
