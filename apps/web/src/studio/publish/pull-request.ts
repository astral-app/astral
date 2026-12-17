const GITHUB_API = 'https://api.github.com';
const FORK_POLLS = 10;
const FORK_POLL_MS = 1500;

export type PublishFile = {
	path: string;
	text?: string;
	bytes?: Uint8Array<ArrayBuffer>;
};

export type PullRequestOptions = {
	token: string;
	repository: string;
	branch: string;
	files: PublishFile[];
	title: string;
	body: string;
};

type Fetch = typeof fetch;

type Permissions = { push?: boolean };

type Repository = { full_name: string; default_branch: string; permissions?: Permissions };

type Account = { login: string };

type TreeEntry = { path: string; mode: string; type: string; content?: string; sha?: string };

type RequestBody = Record<string, string | boolean | string[] | TreeEntry[]>;

type Pointer = { sha: string };

type Reference = { object: Pointer };

type Commit = { tree: Pointer };

type PullRequest = { html_url: string };

/** A GitHub request that failed, with its status, so the caller can tell refusal from absence. */
export class GithubError extends Error {
	constructor(
		readonly status: number,
		message: string,
	) {
		super(message);
	}
}

export function client(token: string, request: Fetch = fetch) {
	return async <T>(method: string, path: string, body?: RequestBody): Promise<T> => {
		const response = await request(`${GITHUB_API}${path}`, {
			method,
			headers: {
				Accept: 'application/vnd.github+json',
				Authorization: `Bearer ${token}`,
				'X-GitHub-Api-Version': '2022-11-28',
			},
			body: body === undefined ? undefined : JSON.stringify(body),
		});

		if (!response.ok) {
			throw new GithubError(
				response.status,
				`GitHub answered ${response.status} to ${method} ${path}`,
			);
		}

		return (await response.json()) as T;
	};
}

function base64(bytes: Uint8Array): string {
	let binary = '';

	for (const byte of bytes) {
		binary += String.fromCharCode(byte);
	}

	return btoa(binary);
}

async function treeEntry(
	github: ReturnType<typeof client>,
	repository: string,
	file: PublishFile,
): Promise<TreeEntry> {
	const entry = { path: file.path, mode: '100644', type: 'blob' };

	if (!file.bytes) {
		return { ...entry, content: file.text ?? '' };
	}

	const blob = await github<Pointer>('POST', `/repos/${repository}/git/blobs`, {
		content: base64(file.bytes),
		encoding: 'base64',
	});

	return { ...entry, sha: blob.sha };
}

function pause(milliseconds: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

/**
 * Commits an addon's files to a new branch, in a fork when the user can't push, and opens a pull request.
 * @param options The token, the target `owner/name`, the new branch, the files, and the pull request's text.
 * @param request The fetch to use; tests pass a fake.
 * @returns The pull request's page.
 */
export async function openPullRequest(
	options: PullRequestOptions,
	request: Fetch = fetch,
): Promise<string> {
	const github = client(options.token, request);
	const { login } = await github<Account>('GET', '/user');
	const target = await github<Repository>('GET', `/repos/${options.repository}`);
	const base = target.default_branch;
	let head = target.full_name;

	if (!target.permissions?.push) {
		head = (await github<Repository>('POST', `/repos/${target.full_name}/forks`, {})).full_name;

		for (let poll = 0; poll < FORK_POLLS; poll += 1) {
			try {
				await github('GET', `/repos/${head}/git/ref/heads/${base}`);
				break;
			} catch {
				await pause(FORK_POLL_MS);
			}
		}

		await github('POST', `/repos/${head}/merge-upstream`, { branch: base }).catch(
			() => undefined,
		);
	}

	const tip = await github<Reference>('GET', `/repos/${target.full_name}/git/ref/heads/${base}`);
	const parent = await github<Commit>(
		'GET',
		`/repos/${target.full_name}/git/commits/${tip.object.sha}`,
	);
	const entries: TreeEntry[] = [];

	for (const file of options.files) {
		entries.push(await treeEntry(github, head, file));
	}

	const tree = await github<Pointer>('POST', `/repos/${head}/git/trees`, {
		base_tree: parent.tree.sha,
		tree: entries,
	});
	const commit = await github<Pointer>('POST', `/repos/${head}/git/commits`, {
		message: options.title,
		tree: tree.sha,
		parents: [tip.object.sha],
	});

	await github('POST', `/repos/${head}/git/refs`, {
		ref: `refs/heads/${options.branch}`,
		sha: commit.sha,
	});

	const pull = await github<PullRequest>('POST', `/repos/${target.full_name}/pulls`, {
		title: options.title,
		body: options.body,
		head: head === target.full_name ? options.branch : `${login}:${options.branch}`,
		base,
		maintainer_can_modify: true,
	});

	return pull.html_url;
}

/**
 * GitHub's own upload page for a folder, the way in when the astral app can't open the pull request itself.
 * @param repository The target `owner/name`.
 * @param folder The folder the files go in.
 * @returns The page's address.
 */
export function uploadPage(repository: string, folder: string): string {
	return `https://github.com/${repository}/upload/HEAD/${folder}`;
}
