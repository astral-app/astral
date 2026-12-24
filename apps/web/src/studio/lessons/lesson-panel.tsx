import './lesson-panel.css';

import { For, Show, createEffect, createMemo, createSignal } from 'solid-js';

import { SdkText } from '~/studio/sdk-text';
import type { Session } from '~/studio/session';
import type { Workspace } from '~/studio/workspace/workspace';
import { Button } from '~/ui';

import { isPassive } from './lesson-steps';
import { checkStep, lessonNamed, type LessonResult } from './lessons';

const SETTLE_MS = 400;
const MARKS = /(`[^`]+`|\*\*[^*]+\*\*)/;

function Prose(props: { text: string }) {
	return (
		<For each={props.text.trim().split(/\n{2,}/)}>
			{(paragraph) => (
				<p>
					<For each={paragraph.split(MARKS)}>
						{(part) => {
							if (part.startsWith('`')) {
								return (
									<code>
										<SdkText text={part.slice(1, -1)} />
									</code>
								);
							}

							return part.startsWith('**') ? (
								<strong>{part.slice(2, -2)}</strong>
							) : (
								part
							);
						}}
					</For>
				</p>
			)}
		</For>
	);
}

type LessonPanelProps = { session: Session; workspace: Workspace };

/**
 * The lesson the open plugin follows: what to write next, and whether the phone shows it working.
 * @param props The session whose phone is checked, and the workspace that keeps the progress.
 * @returns The panel.
 */
export function LessonPanel(props: LessonPanelProps) {
	const progress = () => props.workspace.projects.current?.lesson;
	const lesson = createMemo(() => lessonNamed(progress()?.id));
	const index = () => progress()?.step ?? 0;
	const step = createMemo(() => lesson()?.steps[index()]);
	const [result, setResult] = createSignal<LessonResult>();
	const [checking, setChecking] = createSignal(false);
	const [hinted, setHinted] = createSignal(false);
	let turn = 0;

	async function check(asked: boolean) {
		const current = step();

		if (!current || (!asked && checking())) {
			return;
		}

		turn += 1;
		const mine = turn;

		setChecking(asked);

		const outcome = await checkStep(props.session.control, current);

		if (mine !== turn) {
			return;
		}

		if (asked || outcome.passed) {
			setResult(outcome);
		}

		setChecking(false);
	}

	createEffect(
		() => [progress()?.id, index()] as const,
		() => {
			turn += 1;
			setResult(undefined);
			setHinted(false);
			setChecking(false);
		},
	);

	createEffect(
		() =>
			[
				props.session.control.activity.revision,
				props.session.control.problem,
				step(),
			] as const,
		([, , current]) => {
			if (!current || !isPassive(current) || result()?.passed) {
				return;
			}

			const waiting = setTimeout(() => void check(false), SETTLE_MS);

			return () => clearTimeout(waiting);
		},
	);

	function reach(next: number) {
		const open = props.workspace.projects.open;

		if (open) {
			props.workspace.projects.reachStep(open, next);
		}
	}

	async function solve() {
		const current = step();

		if (
			current &&
			(await props.workspace.dialogs.confirm(
				'Show the solution?',
				'It replaces what is in main.lua. Undo brings your code back.',
				'Show solution',
			))
		) {
			props.session.replaceSource(current.solution, 'Filled in the solution');
		}
	}

	return (
		<Show when={lesson()}>
			{(shown) => (
				<div class='lesson'>
					<ol class='lesson-steps'>
						<For each={shown().steps}>
							{(entry, position) => (
								<li>
									<button
										type='button'
										class='lesson-step'
										aria-current={position() === index() ? 'step' : undefined}
										disabled={position() > index()}
										onClick={() => reach(position())}
									>
										<span aria-hidden='true'>
											{position() < index() ? '✓' : position() + 1}
										</span>
										{entry.title}
									</button>
								</li>
							)}
						</For>
					</ol>
					<Show
						when={step()}
						fallback={
							<div class='lesson-body'>
								<h3>Lesson finished</h3>
								<p>
									The plugin is yours now: change it, push it to a phone, or start
									another lesson from New addon.
								</p>
							</div>
						}
					>
						{(current) => (
							<div class='lesson-body'>
								<h3>{current().title}</h3>
								<Prose text={current().text} />
								<Show when={hinted()}>
									<div class='lesson-hint'>
										<Prose text={current().hint} />
									</div>
								</Show>
								<Show when={result()}>
									{(outcome) => (
										<p
											role='status'
											class={['lesson-result', { passed: outcome().passed }]}
										>
											{outcome().passed ? 'That works.' : outcome().detail}
										</p>
									)}
								</Show>
								<div class='lesson-actions'>
									<Show
										when={result()?.passed}
										fallback={
											<Button
												size='sm'
												disabled={
													checking() || !props.session.control.phone.on
												}
												onClick={() => void check(true)}
											>
												{checking() ? 'Checking…' : 'Check'}
											</Button>
										}
									>
										<Button size='sm' onClick={() => reach(index() + 1)}>
											{index() + 1 < shown().steps.length ? 'Next' : 'Finish'}
										</Button>
									</Show>
									<Button
										variant='secondary'
										size='sm'
										disabled={hinted()}
										onClick={() => setHinted(true)}
									>
										Hint
									</Button>
									<Button
										variant='secondary'
										size='sm'
										onClick={() => void solve()}
									>
										Show solution
									</Button>
								</div>
							</div>
						)}
					</Show>
				</div>
			)}
		</Show>
	);
}
