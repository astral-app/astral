import { For, Show, createSignal } from 'solid-js';

import type { Session } from '~/studio/session';
import { Button } from '~/ui';

import { CrawlPanel } from './crawl-panel';
import { runTests, type TestResult } from './run-tests';
import { TEST_FILE, testStore } from './test-store';

type TestsPanelProps = { session: Session; plugin: string };

/**
 * The plugin's test file and its results on iOS and Android, run in the browser's Pluto.
 * @param props The session holding main.lua and the plugin the tests belong to.
 * @returns The panel.
 */
export function TestsPanel(props: TestsPanelProps) {
	const [results, setResults] = createSignal<TestResult[]>([]);
	const [running, setRunning] = createSignal(false);

	async function run() {
		setRunning(true);

		try {
			setResults(
				await runTests({
					'main.lua': props.session.source,
					[TEST_FILE]: testStore.source(props.plugin),
				}),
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
			<For each={results()}>
				{(result) => (
					<div class={['tests-result', { failed: !result.ok }]}>
						<div class='console-row'>
							<strong>{result.ok ? 'passed' : 'failed'}</strong>
							<span>{result.platform}</span>
							<span class='console-muted'>{Math.round(result.milliseconds)} ms</span>
						</div>
						<Show when={result.error}>
							{(error) => <pre class='console-pre tests-error'>{error()}</pre>}
						</Show>
						<Show when={result.output.length > 0}>
							<pre class='console-pre'>{result.output.join('\n')}</pre>
						</Show>
					</div>
				)}
			</For>
			<CrawlPanel session={props.session} />
		</div>
	);
}
