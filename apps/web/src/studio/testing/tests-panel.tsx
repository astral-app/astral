import { For, Show, createSignal } from 'solid-js';

import type { Session } from '~/studio/session';
import { Button } from '~/ui';

import { CrawlPanel } from './crawl-panel';
import { HuntPanel } from './hunt-panel';
import { runTests, testCells, type Platform, type TestResult } from './run-tests';
import { ScenarioPanel } from './scenario-panel';
import { TEST_FILE, testStore } from './test-store';

type TestsPanelProps = { session: Session; plugin: string };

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

	async function run() {
		const files = {
			'main.lua': props.session.source,
			[TEST_FILE]: testStore.source(props.plugin),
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
				<code>{TEST_FILE}</code>
				<Button variant='primary' size='sm' disabled={running()} onClick={() => void run()}>
					{running() ? 'Running…' : 'Run tests'}
				</Button>
			</div>
			<textarea
				class='tests-source'
				spellcheck={false}
				value={testStore.source(props.plugin)}
				onInput={(event) => testStore.save(props.plugin, event.currentTarget.value)}
			/>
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
								<Show when={finished(cell) && cell}>
									{(done) => (
										<span class='console-muted'>
											{Math.round(done().milliseconds)} ms
										</span>
									)}
								</Show>
							</div>
							<Show when={finished(cell) && cell.error}>
								{(error) => <pre class='console-pre tests-error'>{error()}</pre>}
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
			<HuntPanel session={props.session} plugin={props.plugin} />
			<CrawlPanel session={props.session} />
			<ScenarioPanel session={props.session} />
		</div>
	);
}
