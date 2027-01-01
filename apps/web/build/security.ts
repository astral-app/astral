import { createHash } from 'node:crypto';

import { ISOLATED_PAGE_HEADERS, REVALIDATE, isIsolatedPage } from './isolation';

const INLINE_SCRIPT = /<script(?![^>]*\ssrc=)[^>]*>([\s\S]*?)<\/script>/g;
const EDITOR_WINDOWS = [
	'vscode-webview:',
	'vscode-file:',
	'https://vscode.dev',
	'https://github.dev',
	'https://*.vscode-cdn.net',
];

export const SECURITY_HEADERS = {
	'strict-transport-security': 'max-age=31536000',
	'x-content-type-options': 'nosniff',
	'referrer-policy': 'strict-origin-when-cross-origin',
	'content-security-policy': policy({
		'base-uri': ["'self'"],
		'object-src': ["'none'"],
		'frame-ancestors': ["'self'"],
	}),
};

export const SECURITY_CONTACT = `Contact: https://github.com/astral-app/astral/security/advisories/new
Policy: https://github.com/astral-app/astral/blob/main/SECURITY.md
Canonical: https://astral.llc/.well-known/security.txt
Preferred-Languages: en, de
`;

function policy(rules: Record<string, string[]>): string {
	return Object.entries(rules)
		.map(([name, sources]) => [name, ...sources].join(' '))
		.join('; ');
}

/**
 * Names the scripts written into pages, so a policy can allow these and no others.
 * @param pages The pages' HTML.
 * @returns A source for each script, without repeats.
 */
export function inlineScripts(pages: string[]): string[] {
	const hashes = pages
		.flatMap((page) => [...page.matchAll(INLINE_SCRIPT)])
		.map(([, script = '']) => createHash('sha256').update(script).digest('base64'));

	return [...new Set(hashes)].map((hash) => `'sha256-${hash}'`);
}

/**
 * What the studio's pages may load. Addons reach any website from there, but only the site's own code runs.
 * @param pages The studio pages' HTML.
 * @returns The policy.
 */
export function studioPolicy(pages: string[]): string {
	return policy({
		'default-src': ["'self'"],
		'script-src': ["'self'", "'wasm-unsafe-eval'", ...inlineScripts(pages)],
		'style-src': ["'self'", "'unsafe-inline'"],
		'img-src': ['*', 'data:', 'blob:'],
		'media-src': ['*', 'data:', 'blob:'],
		'font-src': ["'self'", 'data:', 'blob:'],
		'connect-src': ['*', 'data:', 'blob:'],
		'worker-src': ["'self'", 'blob:'],
		'base-uri': ["'none'"],
		'object-src': ["'none'"],
		'frame-ancestors': ["'self'", ...EDITOR_WINDOWS],
	});
}

/**
 * How long the security contact counts, as its format asks for an end.
 * @param now The moment of the build.
 * @returns The file's text.
 */
export function securityText(now: Date): string {
	const end = new Date(now);
	end.setUTCFullYear(end.getUTCFullYear() + 1);

	return `${SECURITY_CONTACT}Expires: ${end.toISOString()}\n`;
}

/**
 * What the website's own server sends with a page.
 * @param pathname The page's path.
 * @param page The page's HTML, whose own scripts may run.
 * @returns The headers.
 */
export function pageHeaders(pathname: string, page: string): Record<string, string> {
	const shared = { ...REVALIDATE, ...SECURITY_HEADERS };

	return isIsolatedPage(pathname)
		? { ...shared, ...ISOLATED_PAGE_HEADERS, 'content-security-policy': studioPolicy([page]) }
		: shared;
}
