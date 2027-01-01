import { For, Match, Show, Switch, createMemo } from 'solid-js';
import { AskPanel } from './ai/ask-panel';

import { Segmented, Tooltip } from '~/ui';

import type { ConsoleTab, Session } from './session';
import type { Workspace } from './workspace/workspace';
import type { Debugger } from './debugging/trace';
import type { Instruments } from './debugging/instruments';

import { ComponentGallery } from './sim/component-gallery';
import { DebuggerPanel } from './debugging/debugger-panel';
import { BridgePanel } from './debugging/bridge-panel';
import { PairPanel } from './ai/pair-panel';
import { NotebookPanel } from './notebook/notebook-panel';
import { ProfilePanel } from './debugging/profile-panel';
import { callText, costText, runLabel, timeline } from './activity';
import { LessonPanel } from './lessons/lesson-panel';
import { MotionPanel } from './motion/motion-panel';
import { RecordingPanel } from './testing/recording-panel';
import { ReadyPanel } from './ready/ready-panel';
import type { Studio } from './studio';
import { TestsPanel } from './testing/tests-panel';
import { PinsPanel } from './debugging/pins-panel';
import { TrafficPanel } from './debugging/traffic-panel';
import { WireScreen } from './sim/wire-screen';
import { createHint } from './commands';
import { HistoryPanel } from './history-panel';
import { KEYS } from './keys';
import { LogLines } from './log-lines';
import { WorldPanel } from './world-panel';
import { ElementsPanel } from './elements/elements-panel';
import { SdkText, sdkLinkIn } from './sdk-text';
import { shaderProblem } from './sim/shader-problem';

type Tab = { tab: ConsoleTab; label: string };

const LESSON: Tab = { tab: 'lesson', label: 'Lesson' };
const TABS: Tab[] = [
	{ tab: 'log', label: 'Log' },
	{ tab: 'phone', label: 'Phone log' },
	{ tab: 'timeline', label: 'Timeline' },
	{ tab: 'history', label: 'History' },
	{ tab: 'recording', label: 'Recording' },
	{ tab: 'motion', label: 'Motion' },
	{ tab: 'discord', label: 'Discord' },
	{ tab: 'wire', label: 'Wire' },
	{ tab: 'components', label: 'Components' },
	{ tab: 'elements', label: 'Elements' },
	{ tab: 'problems', label: 'Problems' },
	{ tab: 'events', label: 'Events' },
	{ tab: 'timers', label: 'Timers' },
	{ tab: 'calls', label: 'Calls' },
	{ tab: 'bridge', label: 'Bridge' },
	{ tab: 'traffic', label: 'Traffic' },
	{ tab: 'notebook', label: 'Notebook' },
	{ tab: 'pair', label: 'Pair' },
	{ tab: 'ask', label: 'Ask offline' },
	{ tab: 'tests', label: 'Tests' },
	{ tab: 'ready', label: 'Ready?' },
	{ tab: 'pins', label: 'Pinned call' },
	{ tab: 'debug', label: 'Debugger' },
	{ tab: 'profile', label: 'Profile' },
];

const CONSOLE_TABS = new Set<string>([LESSON, ...TABS].map((entry) => entry.tab));

export type ConsoleProps = {
	session: Session;
	studio: Studio;
	workspace: Workspace;
	plugin: string;
	title: string;
	debug: Debugger;
	instruments: Instruments;
	hidden: boolean;
	toggle: () => void;
	/** Shows a line of a file, main.lua by default. */
	reveal: (line: number, path?: string) => void;
	/** Changes the code of the open file. */
	write: (text: string) => void;
	/** Opens the dialog that publishes the addon. */
	publish: () => void;
	/** Shows main.lua as a flow. */
	showFlow: () => void;
};

function isTab(value: string): value is ConsoleTab {
	return CONSOLE_TABS.has(value);
}

/**
 * The panel under the editor: log output, problems, and the events, timers and calls core recorded.
 * @param props The session, whether the panel is collapsed, and how to toggle it or jump to a line.
 * @returns The console.
 */
export function Console(props: ConsoleProps) {
	const activity = () => props.session.control.activity;
	const hint = createHint();
	const calls = createMemo(() => activity().entries.filter((entry) => entry.kind === 'call'));
	const dispatches = createMemo(() =>
		activity().entries.filter((entry) => entry.kind === 'gateway'),
	);
	const counts = createMemo<Partial<Record<ConsoleTab, number>>>(() => ({
		log: props.session.control.notes.length,
		phone: props.session.phoneLog.length,
		problems: props.session.problems.filter((problem) => problem.severity !== 'info').length,
		events: activity().events.length,
		timers: activity().timers.length,
		calls: calls().length,
	}));
	const steps = createMemo(() => timeline(activity().entries));
	const hasErrors = createMemo(() =>
		props.session.problems.some((problem) => problem.severity === 'error'),
	);
	const learning = () => props.workspace.projects.current?.lesson !== undefined;
	const shown = () =>
		props.session.consoleTab === 'lesson' && !learning() ? 'log' : props.session.consoleTab;
	const options = createMemo(() =>
		(learning() ? [LESSON, ...TABS] : TABS).map(({ tab, label }) => ({
			value: tab,
			label: (
				<>
					{label}
					<Show when={counts()[tab]}>
						<span class={['pg-count', { alert: tab === 'problems' && hasErrors() }]}>
							{counts()[tab]}
						</span>
					</Show>
				</>
			),
		})),
	);

	async function loadFixture(input: HTMLInputElement) {
		const file = input.files?.[0];

		if (file) {
			props.session.loadGatewayFixture(file.name, await file.text());
		}

		input.value = '';
	}

	function select(tab: string) {
		if (!isTab(tab)) {
			return;
		}

		props.session.consoleTab = tab;

		if (props.hidden) {
			props.toggle();
		}
	}

	return (
		<section class='pg-panel console' aria-label='Console'>
			<nav class='console-tabs' aria-label='Console'>
				<Segmented
					class='pg-seg'
					aria-label='Console'
					options={options()}
					value={shown()}
					onValueChange={(tab) => tab && select(tab)}
				/>
				<Tooltip
					class='pg-icon-button panel-toggle'
					label={hint(props.hidden ? 'Show console' : 'Hide console', KEYS.console)}
					side='top'
					aria-label={props.hidden ? 'Show console' : 'Hide console'}
					aria-expanded={props.hidden ? 'false' : 'true'}
					onClick={() => props.toggle()}
				>
					<svg viewBox='0 0 16 16' aria-hidden='true'>
						<path d='M4 6l4 4 4-4' />
					</svg>
				</Tooltip>
			</nav>
			<Show when={props.session.control.problem}>
				{(error) => (
					<div class='error-banner'>
						<SdkText text={error()} />
					</div>
				)}
			</Show>
			<Show when={shaderProblem()}>
				{(problem) => <div class='error-banner'>The shader, {problem()}</div>}
			</Show>
			<Show when={props.session.deviceNotice}>
				{(notice) => (
					<button
						class='device-banner'
						type='button'
						title='Dismiss'
						onClick={() => (props.session.deviceNotice = null)}
					>
						{notice()}
					</button>
				)}
			</Show>
			<div class='console-body'>
				<Switch>
					<Match when={shown() === 'lesson'}>
						<LessonPanel session={props.session} workspace={props.workspace} />
					</Match>
					<Match when={shown() === 'log'}>
						<LogLines
							lines={props.session.control.notes}
							empty='print() and astral.log() output shows here.'
							reveal={props.reveal}
						/>
						<For each={props.session.warnings}>
							{(warning) => <pre class='console-pre'>{warning}</pre>}
						</For>
					</Match>
					<Match when={props.session.consoleTab === 'phone'}>
						<LogLines
							lines={props.session.phoneLog}
							empty="Push to a device to follow this plugin's log there."
							reveal={props.reveal}
						/>
					</Match>
					<Match when={props.session.consoleTab === 'history'}>
						<HistoryPanel
							session={props.session}
							title={props.title}
							reveal={props.reveal}
							showFlow={props.showFlow}
						/>
					</Match>
					<Match when={props.session.consoleTab === 'recording'}>
						<RecordingPanel session={props.session} title={props.title} />
					</Match>
					<Match when={props.session.consoleTab === 'motion'}>
						<MotionPanel
							session={props.session}
							reveal={props.reveal}
							write={props.write}
						/>
					</Match>
					<Match when={props.session.consoleTab === 'discord'}>
						<WorldPanel control={props.session.control} />
					</Match>
					<Match when={props.session.consoleTab === 'traffic'}>
						<TrafficPanel control={props.session.control} />
					</Match>
					<Match when={props.session.consoleTab === 'pins'}>
						<PinsPanel session={props.session} reveal={props.reveal} />
					</Match>
					<Match when={props.session.consoleTab === 'debug'}>
						<DebuggerPanel session={props.session} debug={props.debug} />
					</Match>
					<Match when={props.session.consoleTab === 'profile'}>
						<ProfilePanel
							session={props.session}
							instruments={props.instruments}
							plugin={props.session.control.addonId}
							reveal={props.reveal}
						/>
					</Match>
					<Match when={props.session.consoleTab === 'tests'}>
						<TestsPanel
							session={props.session}
							plugin={props.plugin}
							reveal={props.reveal}
						/>
					</Match>
					<Match when={props.session.consoleTab === 'ready'}>
						<ReadyPanel
							session={props.session}
							studio={props.studio}
							workspace={props.workspace}
							reveal={props.reveal}
							publish={props.publish}
						/>
					</Match>
					<Match when={props.session.consoleTab === 'wire'}>
						<WireScreen />
					</Match>
					<Match when={props.session.consoleTab === 'components'}>
						<ComponentGallery />
					</Match>
					<Match when={props.session.consoleTab === 'elements'}>
						<ElementsPanel control={props.session.control} />
					</Match>
					<Match when={props.session.consoleTab === 'timeline'}>
						<For
							each={steps()}
							keyed={(step) => step.run.id}
							fallback={<div class='console-empty'>Nothing ran yet.</div>}
						>
							{(step) => (
								<div class='timeline-step'>
									<div class='console-row'>
										<code>{runLabel(step().run)}</code>
										<span class='console-muted'>
											{Math.round(step().run.at)} ms
										</span>
										<span
											class='console-muted timeline-cost'
											title='Time and Lua instructions it took on the simulated phone'
										>
											{costText(step().run)}
										</span>
									</div>
									<For each={step().entries} keyed={(entry) => entry.id}>
										{(entry) => (
											<div class='timeline-entry'>
												<span
													class={[
														'timeline-kind',
														`timeline-${entry().kind}`,
													]}
												>
													{entry().kind}
												</span>
												<code>{entry().text}</code>
											</div>
										)}
									</For>
								</div>
							)}
						</For>
					</Match>
					<Match when={props.session.consoleTab === 'problems'}>
						<For
							each={props.session.problems}
							fallback={<div class='console-empty'>No problems.</div>}
						>
							{(problem) => (
								<div class='problem-item'>
									<button
										class={['problem-row', `problem-${problem.severity}`]}
										type='button'
										onClick={() =>
											props.reveal(problem.line, props.session.openPath)
										}
									>
										<span class='problem-icon' />
										<span class='problem-line'>
											{props.session.openPath}:{problem.line}
										</span>
										<span class='problem-message'>{problem.message}</span>
									</button>
									<Show when={sdkLinkIn(problem.message)}>
										{(docs) => (
											<a
												class='sdk-link problem-docs'
												href={docs()}
												target='_blank'
												rel='noopener'
											>
												Docs
											</a>
										)}
									</Show>
								</div>
							)}
						</For>
					</Match>
					<Match when={props.session.consoleTab === 'events'}>
						<div class='console-row'>
							<code>gateway stream</code>
							<span class='console-muted'>
								{props.session.gatewayFixture
									? `${props.session.gatewayFixture.dispatches.length} recorded dispatches from ${props.session.gatewayFixture.name}`
									: 'six sample dispatches over 4.5 s into the open channel'}
							</span>
							<label
								class='console-fire'
								data-variant='secondary'
								data-size='sm'
								title='A recording from whizzler astral dev gateway record'
							>
								Load recording
								<input
									type='file'
									accept='application/json,.json'
									hidden
									onChange={(event) => void loadFixture(event.currentTarget)}
								/>
							</label>
							<button
								class='console-fire'
								type='button'
								data-variant='secondary'
								data-size='sm'
								onClick={() => props.session.playGateway()}
							>
								Play
							</button>
						</div>
						<For each={dispatches()} keyed={(entry) => entry.id}>
							{(dispatch) => (
								<div class='timeline-entry'>
									<span class='timeline-kind timeline-gateway'>
										{dispatch().outcome}
									</span>
									<code>{dispatch().type}</code>
								</div>
							)}
						</For>
						<For
							each={activity().events}
							keyed={(entry) => `${entry.event}:${entry.types.join()}`}
							fallback={
								<div class='console-empty'>The addon listens to no events.</div>
							}
						>
							{(entry) => (
								<div class='console-row'>
									<code>{entry().event}</code>
									<span class='console-muted'>
										{[
											entry().types.join(', '),
											entry().handlers > 1
												? `${entry().handlers} handlers`
												: '',
										]
											.filter(Boolean)
											.join(' · ')}
									</span>
								</div>
							)}
						</For>
					</Match>
					<Match when={props.session.consoleTab === 'timers'}>
						<For
							each={activity().timers}
							keyed={(timer) => timer.id}
							fallback={<div class='console-empty'>No timers are waiting.</div>}
						>
							{(timer) => (
								<div class='console-row'>
									<code>
										{timer().interval > 0
											? `every ${timer().interval} ms`
											: `after ${timer().delay} ms`}
									</code>
									<button
										class='console-fire'
										type='button'
										data-variant='secondary'
										data-size='sm'
										onClick={() => void props.session.control.fire(timer().id)}
									>
										Fire now
									</button>
								</div>
							)}
						</For>
					</Match>
					<Match when={props.session.consoleTab === 'pair'}>
						<PairPanel session={props.session} />
					</Match>
					<Match when={props.session.consoleTab === 'ask'}>
						<AskPanel session={props.session} />
					</Match>
					<Match when={props.session.consoleTab === 'notebook'}>
						<NotebookPanel session={props.session} name={props.title} />
					</Match>
					<Match when={props.session.consoleTab === 'bridge'}>
						<BridgePanel session={props.session} />
					</Match>
					<Match when={props.session.consoleTab === 'calls'}>
						<For
							each={calls()}
							keyed={(call) => call.id}
							fallback={<div class='console-empty'>No calls yet.</div>}
						>
							{(call) => (
								<div class='console-row'>
									<code>{callText(call())}</code>
								</div>
							)}
						</For>
					</Match>
				</Switch>
			</div>
		</section>
	);
}
