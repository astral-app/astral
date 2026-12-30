import { For, Show, createEffect, createMemo, createSignal, onCleanup } from 'solid-js';

import type { Session } from '~/studio/session';
import { setOutlinedNodes } from '~/studio/sim/outlined-nodes';
import { Button } from '~/ui';

import { AcceptedFindings } from './accepted';
import { CHECKS } from './checks';
import type { Check, Judged, Verdict } from './verdict';

type JudgePanelProps = { session: Session; reveal: (line: number) => void };

const FOLLOWS_AFTER_MS = 1200;

const accepted = new AcceptedFindings();

function Finding(props: JudgePanelProps & { check: Check; verdict: Verdict }) {
	const name = () => `${props.check.id} ${props.verdict.about}`;
	const plugin = () => props.session.control.addonId;
	const isAccepted = () => accepted.has(plugin(), name());

	return (
		<div class={['tests-result', { failed: !props.verdict.soft && !isAccepted() }]}>
			<strong>{props.verdict.title}</strong>
			<Show when={!isAccepted()}>
				<Show when={props.verdict.detail}>
					{(detail) => <p class='console-muted'>{detail()}</p>}
				</Show>
			</Show>
			<Show when={props.verdict.samples}>
				{(samples) => (
					<div class='judge-samples'>
						<For each={samples()}>
							{({ text, color, background }) => (
								<span style={{ color, 'background-color': background }}>
									{text}
								</span>
							)}
						</For>
					</div>
				)}
			</Show>
			<div class='console-row'>
				<Show when={props.verdict.line}>
					{(line) => (
						<Button variant='secondary' size='sm' onClick={() => props.reveal(line())}>
							Show line {line()}
						</Button>
					)}
				</Show>
				<Show when={props.verdict.nodes}>
					{(nodes) => (
						<Button
							variant='secondary'
							size='sm'
							onClick={() => setOutlinedNodes(new Set(nodes()))}
						>
							Outline
						</Button>
					)}
				</Show>
				<Show when={!isAccepted()}>
					<For each={props.verdict.remedies ?? []}>
						{(remedy) => (
							<Button
								variant='secondary'
								size='sm'
								onClick={() =>
									props.session.replaceSource(remedy.source, remedy.label)
								}
							>
								{remedy.label}
							</Button>
						)}
					</For>
				</Show>
				<Button
					variant='secondary'
					size='sm'
					title='Remembered in this browser'
					onClick={() => accepted.set(plugin(), name(), !isAccepted())}
				>
					{isAccepted() ? 'Not meant to be' : 'It is meant to be'}
				</Button>
			</div>
		</div>
	);
}

function CheckRow(props: JudgePanelProps & { check: Check }) {
	const [judged, setJudged] = createSignal<Judged>();
	const [problem, setProblem] = createSignal<string>();
	const [running, setRunning] = createSignal(false);
	const verdicts = createMemo(() => judged()?.verdicts ?? []);

	async function run() {
		setRunning(true);
		setJudged(undefined);
		setProblem(undefined);
		setOutlinedNodes(new Set<number>());

		try {
			const found = await props.check.run(props.session);

			setJudged(found);
			setOutlinedNodes(new Set(found.verdicts.flatMap(({ nodes }) => nodes ?? [])));
		} catch (error) {
			setProblem((error as Error).message);
		} finally {
			setRunning(false);
		}
	}

	let waiting: ReturnType<typeof setTimeout> | undefined;

	function follow() {
		clearTimeout(waiting);
		waiting = setTimeout(() => (running() ? follow() : void run()), FOLLOWS_AFTER_MS);
	}

	createEffect(
		() => props.session.source,
		() => {
			if (props.check.follows && judged()) {
				follow();
			}
		},
	);
	onCleanup(() => clearTimeout(waiting));

	return (
		<div class='tests-crawl'>
			<div class='tests-head'>
				<span>{props.check.name}</span>
				<Button
					variant='secondary'
					size='sm'
					title={props.check.about}
					disabled={running() || !props.session.control.phone.on}
					onClick={() => void run()}
				>
					{running() ? props.check.busy : 'Check'}
				</Button>
			</div>
			<div role='status'>
				<Show when={problem()}>
					{(text) => <pre class='console-pre tests-error'>{text()}</pre>}
				</Show>
				<Show when={judged()}>
					{(found) => <p class='console-muted'>{found().summary}</p>}
				</Show>
			</div>
			<For each={verdicts()}>
				{(verdict) => (
					<Finding
						session={props.session}
						reveal={props.reveal}
						check={props.check}
						verdict={verdict}
					/>
				)}
			</For>
		</div>
	);
}

/**
 * The checks that judge the running addon the way a person would, each with what it found.
 * @param props The session and how to jump to a line.
 * @returns The panel.
 */
export function JudgePanel(props: JudgePanelProps) {
	return (
		<For each={CHECKS}>
			{(check) => <CheckRow session={props.session} reveal={props.reveal} check={check} />}
		</For>
	);
}
