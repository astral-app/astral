import type { ScenarioStep } from '~/studio/testing/scenario';

const ROOT = /^astral\./;

export type LessonStep = {
	title: string;
	text: string;
	hint: string;
	solution: string;
	calls?: string[];
	checks?: ScenarioStep[];
};

export type Lesson = {
	id: string;
	title: string;
	summary: string;
	start: string;
	steps: LessonStep[];
};

/**
 * Whether checking a step only looks at the phone, so it can run after every edit.
 * @param step The step.
 * @returns False when a check presses, opens or evaluates something.
 */
export function isPassive(step: LessonStep): boolean {
	return (step.checks ?? []).every(
		(check) => check.wait !== undefined || check.gone !== undefined,
	);
}

/**
 * The first call a step asks for that the plugin has not made.
 * @param step The step.
 * @param made The paths of the API calls the phone recorded, which leave out `astral.`.
 * @returns The missing call's path.
 */
export function missingCall(step: LessonStep, made: ReadonlySet<string>): string | undefined {
	return (step.calls ?? []).find((path) => !made.has(path.replace(ROOT, '')));
}
