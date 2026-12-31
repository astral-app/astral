import { For, Show, createSignal } from 'solid-js';

import type { Session } from '~/studio/session';
import { download } from '~/studio/export';
import { Button } from '~/ui';
import { playScenario, recordScenario, scenarioToml, type StepOutcome } from './scenario';

const STORAGE_KEY = 'astral.studio.scenario';

const EXAMPLE = `open('settings plugins')
wait('text:Plugins')
for _, name in ipairs({ 'Appearance', 'Notifications' }) do
	wait('text:' .. name, 5)
end
screenshot('plugins')
`;

function savedScript(): string {
	return localStorage.getItem(STORAGE_KEY) ?? EXAMPLE;
}

/**
 * A Lua script that drives the simulated phone step by step, and exports as a scenario for `whizzler astral e2e`.
 * @param props The session whose phone it drives.
 * @returns The panel.
 */
export function ScenarioPanel(props: { session: Session }) {
	const [script, setScript] = createSignal(savedScript());
	const [outcomes, setOutcomes] = createSignal<StepOutcome[]>([]);
	const [problem, setProblem] = createSignal<string>();
	const [playing, setPlaying] = createSignal(false);

	function edit(next: string) {
		setScript(next);
		localStorage.setItem(STORAGE_KEY, next);
	}

	function steps() {
		const recorded = recordScenario(script());

		if ('error' in recorded) {
			setProblem(recorded.error);
			setOutcomes([]);
			return undefined;
		}

		setProblem(undefined);
		return recorded.steps;
	}

	async function play() {
		const recorded = steps();

		if (!recorded) {
			return;
		}

		setOutcomes([]);
		setPlaying(true);

		try {
			await playScenario(
				props.session.control.phone,
				recorded,
				props.session.control.addonId,
				(outcome) => setOutcomes((done) => [...done, outcome]),
			);
		} finally {
			setPlaying(false);
		}
	}

	function exportToml() {
		const recorded = steps();

		if (recorded) {
			const text = scenarioToml('Studio scenario', recorded, props.session.control.addonId);
			download(new Blob([text], { type: 'application/toml' }), 'scenario.toml');
		}
	}

	return (
		<div class='tests-crawl'>
			<div class='tests-head'>
				<span>Scenario</span>
				<Button
					variant='secondary'
					size='sm'
					disabled={playing() || !props.session.control.phone.on}
					onClick={() => void play()}
				>
					{playing() ? 'Playing…' : 'Play'}
				</Button>
				<Button
					variant='secondary'
					size='sm'
					title='A file that whizzler astral e2e runs on a phone or in CI'
					onClick={exportToml}
				>
					Export
				</Button>
			</div>
			<p class='console-muted'>
				Lua with open, press, wait, gone, eval, pause and screenshot; loops and functions
				work.
			</p>
			<textarea
				class='pg-input scenario-script'
				spellcheck={false}
				rows={8}
				value={script()}
				onInput={(event) => edit(event.currentTarget.value)}
			/>
			<Show when={problem()}>
				{(message) => <pre class='console-pre tests-error'>{message()}</pre>}
			</Show>
			<For each={outcomes()}>
				{(outcome) => (
					<div class={['tests-result', { failed: !outcome.passed }]}>
						<div class='console-row'>
							<span>
								{outcome.passed ? '✓' : '✗'} {outcome.step}
							</span>
						</div>
						<Show when={outcome.detail}>
							{(detail) => (
								<pre class={['console-pre', { 'tests-error': !outcome.passed }]}>
									{detail()}
								</pre>
							)}
						</Show>
						<Show when={outcome.picture}>
							{(picture) => <img src={picture()} width={240} alt={outcome.step} />}
						</Show>
					</div>
				)}
			</For>
		</div>
	);
}
