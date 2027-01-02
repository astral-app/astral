import { expect, test } from 'bun:test';

import { addressSafe, headersFile, redirectsFile, slashlessCopy } from '../build/cloudflare';
import { SECURITY_HEADERS, inlineScripts, pageHeaders, securityText } from '../build/security';
import { isBroken, robots, sitemap } from '../build/sitemap';
import worker, { engine } from '../worker';

const ENGINE = '/assets/preview-82TXEWFA.wasm';
const HASH = 'ab'.repeat(32);
const STUDIO_PAGE = '<script>one()</script><script src="/two.js"></script>';
const KNOWN = `:${Buffer.from(HASH, 'hex').toString('base64')}:`;

const FILES: Record<string, string> = {
	[ENGINE]: 'whole',
	[`${ENGINE}.br`]: 'brotli',
	[`${ENGINE}.${HASH}.dcz`]: 'difference',
	'/index.html': 'page',
};

const files = {
	fetch: async (request: Request) => {
		const body = FILES[new URL(request.url).pathname];

		return new Response(body ?? 'missing', { status: body === undefined ? 404 : 200 });
	},
};

function visit(accepted: string, dictionary?: string) {
	const request = new Request(`https://astral.test${ENGINE}`, {
		headers: {
			'accept-encoding': 'gzip, br',
			...(dictionary ? { 'available-dictionary': dictionary } : {}),
		},
	});

	return engine(Object.assign(request, { cf: { clientAcceptEncoding: accepted } }), files);
}

function rules(path: string): string[] {
	const [, block = ''] = `\n\n${headersFile([STUDIO_PAGE])}`.split(`\n\n${path}\n`);

	return block
		.split('\n\n')[0]!
		.split('\n')
		.map((line) => line.trim())
		.filter((line) => line && !line.startsWith('!'));
}

test.each([
	['still has an older engine', 'br, dcz', KNOWN, 'dcz', 'difference'],
	['has an engine without a difference', 'br, dcz', `:${btoa('c'.repeat(32))}:`, 'br', 'brotli'],
	['takes no differences', 'br', KNOWN, 'br', 'brotli'],
	['takes neither', 'gzip', undefined, null, 'whole'],
])('a browser that %s gets the right engine', async (_name, accepted, known, encoding, body) => {
	const answer = await visit(accepted, known);

	expect(answer.headers.get('content-encoding')).toBe(encoding);
	expect(await answer.text()).toBe(body);
	expect(answer.headers.get('content-type')).toBe('application/wasm');
	expect(answer.headers.get('vary')).toBe('accept-encoding, available-dictionary');
	expect(answer.headers.get('use-as-dictionary')).toBe('match="/assets/preview-*.wasm"');
	expect(answer.headers.get('cache-control')).toBe('public, max-age=31536000, immutable');
	expect(answer.headers.get('cross-origin-embedder-policy')).toBe('credentialless');
});

test('an engine the site no longer has stays missing', async () => {
	const gone = new Request('https://astral.test/assets/preview-gone.wasm', {
		headers: { 'accept-encoding': 'br' },
	});

	expect((await worker.fetch(gone, { ASSETS: files })).status).toBe(404);
});

test('every other address is a plain file', async () => {
	const page = new Request('https://astral.test/index.html');
	const answer = await worker.fetch(page, { ASSETS: files });

	expect(await answer.text()).toBe('page');
	expect(answer.headers.has('use-as-dictionary')).toBe(false);
});

test('pages are checked again, hashed files are kept and the studio is isolated', () => {
	expect(rules('/*')).toContain('cache-control: no-cache');
	expect(rules('/assets/*')).toContain('cache-control: public, max-age=31536000, immutable');
	expect(rules('/studio')).toEqual(rules('/studio/*'));
	expect(rules('/studio')).toContain('cross-origin-opener-policy: same-origin');
});

test('moved files point at their new place', () => {
	expect(redirectsFile()).toContain('/release.json /repo/release.json 302\n');
});

test('a page also answers without the slash at its end', () => {
	expect(slashlessCopy('docs/plugins/index.html')).toBe('docs/plugins.html');
	expect(slashlessCopy('index.html')).toBeUndefined();
});

test('built names need no escaping in an address', () => {
	expect(addressSafe('ic_mana_bell@3x')).toBe('ic_mana_bell-3x');
	expect(addressSafe('assets/fira-code.woff2')).toBe('assets/fira-code.woff2');
});

test('every page comes with the security headers', () => {
	for (const [name, value] of Object.entries(SECURITY_HEADERS)) {
		expect(rules('/*')).toContain(`${name}: ${value}`);
	}
});

test('the studio runs its own scripts and no others', () => {
	const policy = rules('/studio').find((line) => line.startsWith('content-security-policy'));
	const hash = new Bun.CryptoHasher('sha256').update('one()').digest('base64');

	expect(inlineScripts([STUDIO_PAGE, STUDIO_PAGE])).toEqual([`'sha256-${hash}'`]);
	expect(policy).toContain(`script-src 'self' 'wasm-unsafe-eval' 'sha256-${hash}';`);
	expect(policy).not.toContain("script-src 'self' 'unsafe-inline'");
	expect(policy).toContain("frame-ancestors 'self' vscode-webview:");
});

test('the sitemap lists pages by their address and leaves moved ones out', () => {
	const text = sitemap('https://astral.test', [
		'index.html',
		'docs/user/overview/index.html',
		'playground/index.html',
	]);

	expect(text.match(/<loc>.*?<\/loc>/g)).toEqual([
		'<loc>https://astral.test/</loc>',
		'<loc>https://astral.test/docs/user/overview</loc>',
	]);
	expect(robots('https://astral.test')).toContain('Sitemap: https://astral.test/sitemap.xml');
});

test('the security contact counts for a year', () => {
	expect(securityText(new Date('2027-01-01T00:00:00Z'))).toContain(
		'Expires: 2028-01-01T00:00:00.000Z',
	);
});

test("the website's own server sends the same page headers", () => {
	const sent = (path: string) =>
		Object.entries(pageHeaders(path, STUDIO_PAGE)).map(([name, value]) => `${name}: ${value}`);

	expect(sent('/')).toEqual(rules('/*'));
	expect(sent('/studio/index.html').toSorted()).toEqual(
		[
			...rules('/*').filter((line) => !line.startsWith('content-security')),
			...rules('/studio'),
		].toSorted(),
	);
});

test('a page that shows the router error is broken', () => {
	expect(isBroken('<strong style="font-size:1rem">Something went wrong!</strong>')).toBe(true);
	expect(isBroken('<p>If something went wrong, start again.</p>')).toBe(false);
});
