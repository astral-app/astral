// The newest astral release on GitHub and its files, keyed by what each file installs.
// The build reads it once for the static page; the page reads it again in the browser to catch a newer one.

export type FileKind =
	| 'ipa'
	| 'ipa-slim'
	| 'deb'
	| 'deb-roothide'
	| 'apks'
	| 'apks-slim'
	| 'module';
export type ReleaseFile = { url: string; size: number };
export type Release = {
	version: string;
	published: string;
	files: Partial<Record<FileKind, ReleaseFile>>;
};

type GitHubAsset = { name: string; size: number; browser_download_url: string };
type GitHubRelease = { tag_name: string; published_at: string; assets: GitHubAsset[] };

// Every release is a beta, and GitHub's "latest" skips betas, so ask for the newest release of any kind.
const endpoint = 'https://api.github.com/repos/astral-app/astral/releases?per_page=1';

// File names carry the version (`astral-0.12.0.ipa`), so match on the shape instead.
const patterns: [FileKind, RegExp][] = [
	['ipa', /^astral-[\d.]+\.ipa$/],
	['ipa-slim', /^astral-[\d.]+-slim\.ipa$/],
	['deb-roothide', /-roothide\.deb$/],
	['deb', /^astral-[\d.]+\.deb$/],
	['apks', /^astral\.apks$/],
	['apks-slim', /^astral-slim\.apks$/],
	['module', /^astral-module\.apk$/],
];

/**
 * Keeps the fields the page shows from GitHub's release.
 * @param release One release from GitHub's API.
 * @returns The release, its version without the `v`.
 */
function toRelease(release: GitHubRelease): Release {
	const files: Release['files'] = {};

	for (const [kind, pattern] of patterns) {
		const asset = release.assets.find((candidate) => pattern.test(candidate.name));

		if (asset) {
			files[kind] = { url: asset.browser_download_url, size: asset.size };
		}
	}

	return {
		version: release.tag_name.replace(/^v/, ''),
		published: release.published_at,
		files,
	};
}

/**
 * Fetches the newest release.
 * @param token A GitHub token for a higher rate limit, at build time only.
 * @returns The release, or `null` when GitHub can't be reached.
 */
export async function fetchLatestRelease(token?: string): Promise<Release | null> {
	try {
		const response = await fetch(endpoint, {
			headers: {
				accept: 'application/vnd.github+json',
				...(token ? { authorization: `Bearer ${token}` } : {}),
			},
		});

		if (!response.ok) {
			return null;
		}

		const [release] = (await response.json()) as GitHubRelease[];

		return release ? toRelease(release) : null;
	} catch {
		return null;
	}
}

/**
 * A file size the way people read it.
 * @param bytes The size in bytes.
 * @returns The size in MB, whole numbers past 10.
 */
export function formatSize(bytes: number): string {
	const mb = bytes / 1_000_000;

	return `${mb >= 10 ? Math.round(mb) : mb.toFixed(1)} MB`;
}
