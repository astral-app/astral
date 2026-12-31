import type { AppComparison } from './app-check';

/** What the comparison with the release found, in words. */
export type Verdict = { level: 'good' | 'loses' | 'stops'; title: string; lines: string[] };

const UNKNOWN: Verdict = {
	level: 'loses',
	title: 'Unknown version',
	lines: [
		"There is no list of this version's files to compare with, so nobody can say whether something was added.",
	],
};

function inExtension(file: string): boolean {
	return file.startsWith('PlugIns/');
}

/**
 * Puts a comparison into words.
 * @param version The version of astral the app says it is.
 * @param comparison What differs, or undefined when the version is unknown.
 * @returns The verdict and one line for each difference.
 */
export function verdict(version: string | null, comparison: AppComparison | undefined): Verdict {
	if (!version || !comparison) {
		return UNKNOWN;
	}

	const missing = comparison.missing.filter((file) => !inExtension(file));
	const lines = [
		...comparison.changed.map(({ file, how }) => `${file}: ${how.join(', ')}`),
		...comparison.added.map((file) => `${file} was added`),
		...missing.map((file) => `${file} is missing`),
	];

	return lines.length === 0
		? {
				level: 'good',
				title: `This is astral ${version}, only signed again`,
				lines: [
					'Every program and file is the released one. Only the name, ID and profile were not compared, because signers change them.',
				],
			}
		: { level: 'stops', title: `This is not the released astral ${version}`, lines };
}
