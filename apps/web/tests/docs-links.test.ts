import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { basename, join } from 'node:path';

const docs = join(import.meta.dir, '../../../docs');
const WRITTEN_SECTIONS = ['user', 'developer'];
const GENERATED = ['/docs/developer/discord-compatibility'];
const LINK = /\]\((\/docs\/[^)#\s]+)/g;

function pagesIn(section: string): string[] {
	return [...new Bun.Glob('**/*.mdx').scanSync(join(docs, section))].map((file) =>
		join(section, file),
	);
}

test('every link between written docs pages leads to a page', () => {
	const files = WRITTEN_SECTIONS.flatMap(pagesIn);
	const addresses = new Set([
		...GENERATED,
		...files.map((file) => `/docs/${file.split('/')[0]}/${basename(file, '.mdx')}`),
	]);
	const broken = files.flatMap((file) =>
		[...readFileSync(join(docs, file), 'utf8').matchAll(LINK)]
			.map((match) => match[1])
			.filter((address) => WRITTEN_SECTIONS.includes(address.split('/')[2]))
			.filter((address) => !addresses.has(address))
			.map((address) => `${file}: ${address}`),
	);

	expect(broken).toEqual([]);
});
