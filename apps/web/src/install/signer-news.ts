// Problems with the signing tools, read live from the repository so they need no new site build.
import type { RouteError } from './sideload-routes';

type SignerNews = Record<
	'tool' | 'from' | 'until' | 'shown' | 'meaning' | 'source' | 'href',
	string
>;

const ADDRESS =
	'https://raw.githubusercontent.com/astral-app/astral/main/packages/release/signer-news.toml';
const DATE_LENGTH = '2026-12-24'.length;
const ENTRY = '[[entries]]';
const FIELD = /^(\w+) = (".*")$/gm;

/**
 * Reads the news file: tables of plain strings, the one part of TOML it uses.
 * @param text The file's text.
 * @returns Every entry.
 */
export function parseNews(text: string): SignerNews[] {
	return text
		.split(ENTRY)
		.slice(1)
		.map((entry) => {
			const fields = [...entry.matchAll(FIELD)];

			return Object.fromEntries(
				fields.map(([, key, value]) => [key, JSON.parse(value!)]),
			) as SignerNews;
		});
}

/**
 * Keeps the news about one tool that has not expired.
 * @param news Every entry.
 * @param tool The tool of the shown route.
 * @param today The date, as YYYY-MM-DD.
 * @returns The entries as errors the route card can show.
 */
export function currentNews(
	news: SignerNews[],
	tool: string | undefined,
	today: string,
): RouteError[] {
	return news
		.filter((entry) => entry.tool === tool && entry.from <= today && today <= entry.until)
		.filter((entry) => entry.href.startsWith('https://'))
		.map((entry) => ({
			shown: entry.shown,
			meaning: entry.meaning,
			link: { label: entry.source, href: entry.href },
		}));
}

/** @returns Today's date, as YYYY-MM-DD. */
export function today(): string {
	return new Date().toISOString().slice(0, DATE_LENGTH);
}

/** @returns Every entry, or none when GitHub can't be reached. */
export async function fetchSignerNews(): Promise<SignerNews[]> {
	try {
		const response = await fetch(ADDRESS);

		return response.ok ? parseNews(await response.text()) : [];
	} catch {
		return [];
	}
}
