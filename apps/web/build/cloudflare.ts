import { IMMUTABLE, ISOLATED_PAGE_HEADERS, REVALIDATE } from './isolation';
import { SECURITY_HEADERS, studioPolicy } from './security';

type Headers = Record<string, string>;
type Moved = { from: string; to: string };

const PAGE = '/index.html';
const TEXT = 'text/plain; charset=utf-8';

/** Files people may still ask for at their old address. */
export const MOVED: Moved[] = [
	'release.json',
	'app-repo-slim.json',
	'app-repo-daily.json',
	'app-repo-daily-slim.json',
].map((name) => ({ from: `/${name}`, to: `/repo/${name}` }));

// Cloudflare compresses by type and leaves the types of these files alone, so they go out as text.
const COMPRESSED_AS_TEXT = [
	'/assets/*.bin',
	'/assets/*.lua',
	'/assets/*.pack',
	'/assets/*.toml',
	'/discord-strings/*.bin',
];

function headers(studioPages: string[]): [string, Headers][] {
	const studio = {
		...ISOLATED_PAGE_HEADERS,
		'content-security-policy': studioPolicy(studioPages),
	};

	return [
		['/*', { ...REVALIDATE, ...SECURITY_HEADERS }],
		['/studio', studio],
		['/studio/*', studio],
		['/assets/*', IMMUTABLE],
		...COMPRESSED_AS_TEXT.map((path): [string, Headers] => [path, { 'content-type': TEXT }]),
	];
}

function rule([path, headers]: [string, Headers]): string {
	const lines = Object.entries(headers).flatMap(([name, value]) => [
		`  ! ${name}`,
		`  ${name}: ${value}`,
	]);

	return [path, ...lines].join('\n');
}

/**
 * Keeps a built file's name to letters an address carries as they are, since Cloudflare moves requests for the others.
 * @param name The file's name.
 * @returns The name to write.
 */
export function addressSafe(name: string): string {
	return name.replaceAll(/[^\w./-]/g, '-');
}

/**
 * The `_headers` file Cloudflare reads.
 * @param studioPages The studio pages' HTML, whose own scripts may run.
 * @returns Its text.
 */
export function headersFile(studioPages: string[]): string {
	return `${headers(studioPages).map(rule).join('\n\n')}\n`;
}

/**
 * The `_redirects` file Cloudflare reads.
 * @returns Its text.
 */
export function redirectsFile(): string {
	return MOVED.map(({ from, to }) => `${from} ${to} 302\n`).join('');
}

/**
 * Names the copy that answers a page's address without the slash at its end, which would move to the slash without it.
 * @param path A built file.
 * @returns The copy's path, or undefined when the file needs none.
 */
export function slashlessCopy(path: string): string | undefined {
	return path.endsWith(PAGE) ? `${path.slice(0, -PAGE.length)}.html` : undefined;
}
