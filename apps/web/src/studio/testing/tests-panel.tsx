import { For, Show, createSignal } from 'solid-js';

import type { Session } from '~/studio/session';
import { JudgePanel } from '~/studio/judge/judge-panel';
import { MovedTapPanel } from '~/studio/judge/moved-tap-panel';
import { MAIN_FILE } from '~/studio/workspace/plugin-files';
import { Button } from '~/ui';

import { CrawlPanel } from './crawl-panel';
import { EffectPanel } from './effect-panel';
import { FindEdit } from './find-edit-panel';
import { HuntPanel } from './hunt-panel';
import { PhoneTests } from './phone-tests';
import { runTests, testCells, testFiles, type Platform, type TestResult } from './run-tests';
import { ScenarioPanel } from './scenario-panel';
import { TEST_FILE, testStore } from './test-store';

type TestsPanelProps = { session: Session; plugin: string; reveal: (line: number) => void };

type Cell = { file: string; platform: Platform } | TestResult;

function finished(cell: Cell): cell is TestResult {
	return 'ok' in cell;
}

function cellState(cell: Cell): string {
	if (!finished(cell)) {
		return 'running';
	}

	return cell.ok ? 'passed' : 'failed';
}

/**
 * The plugin's test file and its results on iOS and Android, run in the browser's Pluto.
 * @param props The session holding main.lua and the plugin the tests belong to.
 * @returns The panel.
 */
export function TestsPanel(props: TestsPanelProps) {
	const [results, setResults] = createSignal<Cell[]>([]);
	const [running, setRunning] = createSignal(false);

	const test = () => props.session.files[TEST_FILE] ?? testStore.source(props.plugin);
	const others = () =>
		testFiles(props.session.files).filter((path: string) => path !== TEST_FILE);

	async function run() {
		const files = {
			...(others().length === 0 ? { [TEST_FILE]: test() } : {}),
			...props.session.files,
			[MAIN_FILE]: props.session.source,
		};

		setRunning(true);
		setResults(testCells(files).map((cell) => ({ ...cell })));

		try {
			await runTests(files, (index, result) =>
				setResults((cells) => cells.map((cell, at) => (at === index ? result : cell))),
			);
		} finally {
			setRunning(false);
		}
	}

	return (
		<div class='tests-panel'>
			<div class='tests-head'>
				<code>
					{others().length === 0 ? TEST_FILE : testFiles(props.session.files).join(', ')}
				</code>
				<Button variant='primary' size='sm' disabled={running()} onClick={() => void run()}>
					{running() ? 'Running…' : 'Run tests'}
				</Button>
			</div>
			<Show when={others().length === 0}>
				<textarea
					class='tests-source'
					spellcheck={false}
					value={test()}
					onInput={(event) =>
						props.session.keepFile(TEST_FILE, event.currentTarget.value)
					}
				/>
			</Show>
			<div class='tests-grid'>
				<For each={results()}>
					{(cell) => (
						<div
							class={[
								'tests-result',
								{ failed: finished(cell) && !cell.ok, running: !finished(cell) },
							]}
						>
							<div class='console-row'>
								<strong>{cellState(cell)}</strong>
								<span>{cell.platform}</span>
								<Show when={others().length > 0}>
									<code>{cell.file}</code>
								</Show>
								<Show when={finished(cell) && cell}>
									{(done) => (
										<span class='console-muted'>
											{Math.round(done().milliseconds)} ms
										</span>
									)}
								</Show>
							</div>
							<Show when={finished(cell) && cell.error}>
								{(error) => (
									<>
										<pre class='console-pre tests-error'>{error()}</pre>
										<FindEdit
											session={props.session}
											file={cell.file}
											source={props.session.files[cell.file] ?? test()}
											platform={cell.platform}
											error={error()}
										/>
									</>
								)}
							</Show>
							<Show when={finished(cell) && cell.output.length > 0 && cell}>
								{(done) => (
									<pre class='console-pre'>{done().output.join('\n')}</pre>
								)}
							</Show>
						</div>
					)}
				</For>
			</div>
			<PhoneTests session={props.session} />
			<EffectPanel session={props.session} plugin={props.plugin} />
			<HuntPanel session={props.session} plugin={props.plugin} />
			<CrawlPanel session={props.session} />
			<MovedTapPanel session={props.session} reveal={props.reveal} />
			<JudgePanel session={props.session} reveal={props.reveal} />
			<ScenarioPanel session={props.session} />
		</div>
	);
}
