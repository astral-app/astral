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

function shownText(locator: string): string {
	return locator.replace(/^(text|id):/, '');
}

/**
 * What is wrong when a check fails, said to the person following the lesson.
 * @param check The check that failed.
 * @returns The sentence, or undefined when only the phone's own answer explains it.
 */
export function checkProblem(check: ScenarioStep): string | undefined {
	if (check.wait !== undefined) {
		return `The phone does not show “${shownText(check.wait)}” yet.`;
	}

	if (check.gone !== undefined) {
		return `The phone still shows “${shownText(check.gone)}”.`;
	}

	return check.press === undefined
		? undefined
		: `There is no “${shownText(check.press)}” to press on the phone yet.`;
}
