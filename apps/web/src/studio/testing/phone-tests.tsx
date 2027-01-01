import { For, Show, createEffect, createSignal, onCleanup } from 'solid-js';

import type { PhoneTestNews } from '~/studio/phone-control';
import type { Session } from '~/studio/session';
import { Button } from '~/ui';

import { FindEdit } from './find-edit-panel';
import { phoneTestFiles } from './test-files';

type Step = PhoneTestNews['steps'][number];

type Run = { file: string; source: string; progress: PhoneTestNews['progress']; steps: Step[] };

const STATES = { running: 'Running', passed: 'Passed', failed: 'Failed' };
const MOST_STEPS = 200;

function lineOf(run: Run): number {
	return run.progress.state === 'passed' ? 0 : run.progress.line;
}

function problemOf(run: Run): string {
	return run.progress.state === 'failed' ? run.progress.message : '';
}

function Script(props: { run: Run }) {
	let list: HTMLPreElement | undefined;

	createEffect(
		() => lineOf(props.run),
		(line) => {
			list?.children[line - 1]?.scrollIntoView({ block: 'nearest' });
		},
	);

	return (
		<pre class='phone-test-script' ref={(element) => (list = element)}>
			<For each={props.run.source.split('\n')}>
				{(text, index) => (
					<div
						class={[
							'phone-test-line',
							{
								current:
									props.run.progress.state === 'running' &&
									lineOf(props.run) === index() + 1,
								failed:
									props.run.progress.state === 'failed' &&
									lineOf(props.run) === index() + 1,
							},
						]}
					>
						<span>{index() + 1}</span>
						<code>{text}</code>
					</div>
				)}
			</For>
		</pre>
	);
}

/**
 * Runs the addon's `tests/phone` files on the phone beside the panel and follows them line by line. The phone starts
 * as new for each test and stays on where the test ended, so a failed one can be looked at.
 * @param props The session with the files and the phone.
 * @returns The panel, or nothing when the addon has no such test.
 */
export function PhoneTests(props: { session: Session }) {
	const [run, setRun] = createSignal<Run | null>(null);
	const files = () => phoneTestFiles(props.session.files);
	const isRunning = () => run()?.progress.state === 'running';

	function hear(news: PhoneTestNews) {
		setRun(
			(current) =>
				current && {
					...current,
					progress: news.progress,
					steps: [...current.steps, ...news.steps].slice(-MOST_STEPS),
				},
		);
	}

	async function start(file: string) {
		const source = props.session.files[file] ?? '';

		setRun({ file, source, progress: { state: 'running', line: 0 }, steps: [] });

		try {
			await props.session.control.testOnPhone(file, source, hear);
		} catch (error) {
			hear({
				steps: [],
				progress: { state: 'failed', line: 0, message: (error as Error).message },
			});
		}
	}

	async function stop() {
		setRun(null);
		await props.session.control.stopTest().catch(() => undefined);
	}

	onCleanup(() => {
		if (isRunning()) {
			void props.session.control.stopTest().catch(() => undefined);
		}
	});

	return (
		<Show when={files().length > 0}>
			<div class='tests-crawl'>
				<For each={files()}>
					{(file) => (
						<div class='tests-head'>
							<code>{file}</code>
							<Button
								size='sm'
								disabled={isRunning()}
								onClick={() => void start(file)}
							>
								Run on the phone
							</Button>
						</div>
					)}
				</For>
				<Show when={run()}>
					{(shown) => (
						<div
							class={[
								'tests-result',
								{
									failed: shown().progress.state === 'failed',
									running: shown().progress.state === 'running',
								},
							]}
							data-state={shown().progress.state}
						>
							<div class='tests-head'>
								<strong>{STATES[shown().progress.state]}</strong>
								<code>{shown().file}</code>
								<Show when={isRunning()}>
									<Button size='sm' onClick={() => void stop()}>
										Stop
									</Button>
								</Show>
							</div>
							<Show when={problemOf(shown())}>
								{(problem) => (
									<>
										<pre class='console-pre tests-error'>{problem()}</pre>
										<FindEdit
											session={props.session}
											file={shown().file}
											source={shown().source}
											error={problem()}
										/>
									</>
								)}
							</Show>
							<Script run={shown()} />
							<ol class='phone-test-steps'>
								<For each={shown().steps}>
									{(step) => (
										<li>
											Line {step.line}: {step.act} {step.about}
										</li>
									)}
								</For>
							</ol>
						</div>
					)}
				</Show>
			</div>
		</Show>
	);
}
