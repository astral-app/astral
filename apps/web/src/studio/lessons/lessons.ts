import type { PhoneControl } from '~/studio/phone-control';
import { playScenario, type StepOutcome } from '~/studio/testing/scenario';

import { missingCall, type Lesson, type LessonStep } from './lesson-steps';

export type LessonResult = { passed: boolean; detail?: string };

const ORDER = ['greeting', 'counter', 'author-pill', 'slash-command', 'events'];

const files = import.meta.glob<Lesson>('../../../../../packages/lessons/*.toml', {
	import: 'default',
	eager: true,
});

/** Every lesson, easiest first. */
export const lessons: Lesson[] = Object.values(files).toSorted(
	(left, right) => ORDER.indexOf(left.id) - ORDER.indexOf(right.id),
);

/**
 * @param id A lesson's id.
 * @returns The lesson, or undefined when there is none by that name.
 */
export function lessonNamed(id: string | undefined): Lesson | undefined {
	return lessons.find((lesson) => lesson.id === id);
}

function failure(outcome: StepOutcome): string {
	return outcome.detail ?? `${outcome.step} did not work`;
}

/**
 * Checks a step against the plugin as it runs on the phone now.
 * @param control The phone.
 * @param step The step.
 * @returns Whether it passed, and what is missing when it did not.
 */
export async function checkStep(control: PhoneControl, step: LessonStep): Promise<LessonResult> {
	if (control.problem) {
		return { passed: false, detail: control.problem };
	}

	let failed: string | undefined;

	await playScenario(control.phone, step.checks ?? [], control.addonId, (outcome) => {
		failed ??= outcome.passed ? undefined : failure(outcome);
	});

	if (failed) {
		return { passed: false, detail: failed };
	}

	const made = new Set(
		control.activity.entries.flatMap((entry) =>
			entry.kind === 'call' && entry.plugin === control.addonId ? [entry.path] : [],
		),
	);
	const missing = missingCall(step, made);

	return missing
		? { passed: false, detail: `The plugin has not called ${missing} yet.` }
		: { passed: true };
}
