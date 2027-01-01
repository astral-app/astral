import type { ConsoleTab } from '~/studio/session';
import type { Deed } from '~/studio/testing/hunt';

/** Something a check says about the addon. */
export type Finding = {
	/** What it is about, the same in every run, so the same thing is listed once. */
	about: string;
	title: string;
	detail?: string;
	/** Only worth knowing; the addon can be published as it is. */
	soft?: boolean;
	path?: string;
	line?: number;
	/** The way to see it happen on the phone. */
	replay?: Deed[];
};

/** One check of the whole addon, and the tab that shows more of it. */
export type ReadyStep = {
	id: string;
	name: string;
	tab?: ConsoleTab;
	run: (isStopped: () => boolean) => Promise<Finding[]>;
};

export type StepState = 'waiting' | 'running' | 'done' | 'failed';

export type StepResult = { step: ReadyStep; state: StepState; findings: Finding[] };

/** One line of the list: a finding and the check it comes from. */
export type Listed = { finding: Finding; step: ReadyStep };

/**
 * Runs every check, one after another. One that can't be done counts as a problem, so nothing is called ready that
 * wasn't looked at.
 * @param steps The checks.
 * @param report Receives the state of all of them after each change.
 * @param isStopped Whether to end early.
 * @returns The last state.
 */
export async function runReady(
	steps: ReadyStep[],
	report: (results: StepResult[]) => void,
	isStopped: () => boolean,
): Promise<StepResult[]> {
	let results = steps.map((step): StepResult => ({ step, state: 'waiting', findings: [] }));
	const set = (index: number, state: StepState, findings: Finding[] = []) => {
		results = results.map((result, at) =>
			at === index ? { ...result, state, findings } : result,
		);
		report(results);
	};

	for (const [index, step] of steps.entries()) {
		if (isStopped()) {
			break;
		}

		set(index, 'running');

		try {
			const findings = await step.run(isStopped);

			set(index, isStopped() ? 'waiting' : 'done', findings);
		} catch (failure) {
			set(index, 'failed', [
				{
					about: `${step.id} failed`,
					title: `${step.name} could not be checked`,
					detail: failure instanceof Error ? failure.message : String(failure),
				},
			]);
		}
	}

	return results;
}

/**
 * Lists what was found, what keeps the addon from being ready first, each thing once.
 * @param results The checks' results.
 * @returns The findings.
 */
export function listed(results: StepResult[]): Listed[] {
	const seen = new Set<string>();
	const all = results
		.flatMap(({ step, findings }) => findings.map((finding) => ({ finding, step })))
		.filter(({ finding }) => {
			const isNew = !seen.has(finding.about);

			seen.add(finding.about);

			return isNew;
		});

	return [
		...all.filter(({ finding }) => !finding.soft),
		...all.filter(({ finding }) => finding.soft),
	];
}

/**
 * Whether the addon can be published: every check ran to its end and none found a problem.
 * @param results The checks' results.
 * @returns True when it's ready.
 */
export function isReady(results: StepResult[]): boolean {
	return (
		results.length > 0 &&
		results.every(
			({ state, findings }) => state === 'done' && findings.every(({ soft }) => soft),
		)
	);
}
