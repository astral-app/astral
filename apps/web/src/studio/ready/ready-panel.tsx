import './ready-panel.css';

import { For, Show, createEffect, createMemo, createSignal, onCleanup } from 'solid-js';

import type { Deed } from '~/studio/testing/hunt';
import { Button } from '~/ui';

import { isReady, listed, runReady, type Listed, type StepResult } from './ready';
import { readySteps, type ReadyHost } from './steps';

type ReadyPanelProps = ReadyHost & {
	/** Shows a line of a file, main.lua by default. */
	reveal: (line: number, path?: string) => void;
	publish: () => void;
};

const TAB_NAMES: Record<string, string> = { tests: 'Tests', problems: 'Problems' };

/**
 * Runs every check of the open addon and lists what they found, what keeps it from being published first.
 * @param props The session, the studio, the workspace, and how to jump to a line or publish.
 * @returns The panel.
 */
export function ReadyPanel(props: ReadyPanelProps) {
	const [results, setResults] = createSignal<StepResult[]>([]);
	const [checked, setChecked] = createSignal('');
	const [isRunning, setIsRunning] = createSignal(false);
	const findings = createMemo(() => listed(results()));
	const problems = () => findings().filter(({ finding }) => !finding.soft).length;
	const finished = () => results().filter(({ state }) => state === 'done' || state === 'failed');
	const current = () => results().find(({ state }) => state === 'running');
	const isOutdated = () => checked() !== '' && checked() !== props.workspace.signature;
	let turn = 0;

	function stop() {
		turn += 1;
		setIsRunning(false);
	}

	onCleanup(() => {
		turn += 1;
	});
	createEffect(
		() => props.workspace.projects.open?.addon,
		() => {
			stop();
			setResults([]);
			setChecked('');
		},
	);

	async function start() {
		const mine = (turn += 1);

		setIsRunning(true);
		setChecked(props.workspace.signature);
		await runReady(
			readySteps(props),
			(found) => mine === turn && setResults(found),
			() => mine !== turn,
		);

		if (mine === turn) {
			setIsRunning(false);
		}
	}

	function conclusion(): string {
		const step = current();

		if (step) {
			return `${finished().length} of ${results().length} checks done. Looking at: ${step.step.name}`;
		}

		if (isOutdated()) {
			return 'You changed the addon since. Check it again.';
		}

		if (isReady(results())) {
			return 'Ready to publish. No check found a problem.';
		}

		return problems() > 0
			? `Not ready: ${problems()} ${problems() === 1 ? 'problem' : 'problems'} found.`
			: 'Stopped before every check ended.';
	}

	async function replay(deeds: Deed[]) {
		await props.session.control.phone.tool('phone_hunt', {
			command: 'replay',
			plugin: props.session.control.addonId,
			attempt: { seed: 0, deeds },
		});
	}

	const row = ({ finding, step }: Listed) => (
		<div class={['tests-result', { failed: !finding.soft, running: finding.soft }]}>
			<strong>{finding.title}</strong>
			<Show when={finding.detail}>
				{(detail) => <p class='console-muted ready-detail'>{detail()}</p>}
			</Show>
			<div class='console-row'>
				<span class='console-muted'>{step.name}</span>
				<Show when={finding.line}>
					{(line) => (
						<Button
							variant='secondary'
							size='sm'
							onClick={() => props.reveal(line(), finding.path)}
						>
							Show line {line()}
						</Button>
					)}
				</Show>
				<Show when={finding.replay}>
					{(deeds) => (
						<Button variant='secondary' size='sm' onClick={() => void replay(deeds())}>
							Show it on the phone
						</Button>
					)}
				</Show>
				<Show when={step.tab}>
					{(tab) => (
						<Button
							variant='secondary'
							size='sm'
							onClick={() => (props.session.consoleTab = tab())}
						>
							Open {TAB_NAMES[tab()] ?? tab()}
						</Button>
					)}
				</Show>
			</div>
		</div>
	);

	return (
		<div class='tests-panel'>
			<div class='tests-head'>
				<span role='status'>
					{results().length > 0 || isRunning()
						? conclusion()
						: 'Runs every check at once: its details, code, languages, tests, screens on iOS and Android, and a hunt for bugs.'}
				</span>
				<Button
					variant={isRunning() ? 'secondary' : 'primary'}
					size='sm'
					onClick={() => (isRunning() ? stop() : void start())}
				>
					{isRunning() ? 'Stop' : 'Check everything'}
				</Button>
			</div>
			<Show when={!isRunning() && !isOutdated() && isReady(results())}>
				<Button variant='primary' size='sm' onClick={() => props.publish()}>
					Publish…
				</Button>
			</Show>
			<For each={findings()}>{row}</For>
			<Show when={results().length > 0}>
				<ul class='ready-steps'>
					<For each={results()}>
						{({ step, state, findings: found }) => (
							<li data-state={found.some(({ soft }) => !soft) ? 'failed' : state}>
								{step.name}
							</li>
						)}
					</For>
				</ul>
			</Show>
		</div>
	);
}
