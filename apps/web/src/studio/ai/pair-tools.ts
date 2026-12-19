import type { ApiEntry, Problem } from '~/studio/engine/tools';

const MOST_MATCHES = 25;
const MOST_LOG_LINES = 40;

/**
 * The API entries that best match a search, scored by how many of its words appear in the path, detail and doc.
 * @param entries Every entry of the SDK.
 * @param query Words to look for, such as `toast success`.
 * @returns The matches, best first, as lines the model reads.
 */
export function searchApi(entries: Iterable<ApiEntry>, query: string): string {
	const words = query
		.toLowerCase()
		.split(/[\s.,:()]+/)
		.filter(Boolean);
	const scored = [...entries]
		.map((entry) => {
			const path = entry.path.toLowerCase();
			const text = `${entry.detail} ${entry.doc}`.toLowerCase();
			const score = words.reduce(
				(total, word) =>
					total + (path.includes(word) ? 3 : 0) + (text.includes(word) ? 1 : 0),
				0,
			);

			return { entry, score };
		})
		.filter(({ score }) => score > 0)
		.toSorted(
			(left, right) =>
				right.score - left.score || left.entry.path.localeCompare(right.entry.path),
		)
		.slice(0, MOST_MATCHES);

	if (scored.length === 0) {
		return `Nothing in the API matches "${query}".`;
	}

	return scored
		.map(
			({ entry }) =>
				`${entry.path} (${entry.kind}) ${entry.detail}\n  ${entry.doc.replaceAll('\n', ' ')}`,
		)
		.join('\n');
}

/**
 * What the model learns after its plugin ran in the sim: lint problems, whether it started, and what it logged.
 * @param problems The studio's problems for the source.
 * @param failure Why the plugin stopped, or null when it runs.
 * @param log What it logged, oldest first.
 * @returns The report.
 */
export function runReport(problems: Problem[], failure: string | null, log: string[]): string {
	const serious = problems.filter((problem) => problem.severity !== 'info');
	const lines = [failure ? `The plugin failed: ${failure}` : 'The plugin is running.'];

	lines.push(
		serious.length === 0
			? 'No lint problems.'
			: serious
					.map(
						(problem) =>
							`line ${problem.line}: ${problem.severity}: ${problem.message}`,
					)
					.join('\n'),
	);

	if (log.length > 0) {
		lines.push(`Log:\n${log.slice(-MOST_LOG_LINES).join('\n')}`);
	}

	return lines.join('\n');
}

/**
 * The Lua between the first fenced block in a reply, for a model that answered with code instead of running it.
 * @param text The reply.
 * @returns The code, or undefined.
 */
export function fencedLua(text: string): string | undefined {
	return /```(?:lua|pluto)?\n([\s\S]*?)```/.exec(text)?.[1];
}
