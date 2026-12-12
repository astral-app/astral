import { For, Match, Show, Switch, createMemo } from 'solid-js';

import type { JsonValue } from '~/server/sync';
import { Segmented, Tooltip } from '~/ui';

import type { ConsoleTab, Session } from './session';
import type { Debugger } from './debugging/trace';

import { ComponentGallery } from './sim/component-gallery';
import { DebuggerPanel } from './debugging/debugger-panel';
import { DevicePreview } from './sim/device-preview';
import { costText, timeline } from './sim/timeline';
import { TestsPanel } from './testing/tests-panel';
import { WireScreen } from './sim/wire-screen';
import { createHint } from './commands';
import { list } from './sim/report';
import { KEYS } from './keys';
import { SdkText, sdkLinkIn } from './sdk-text';

type Tab = { tab: ConsoleTab; label: string };

const TABS: Tab[] = [
	{ tab: 'log', label: 'Log' },
	{ tab: 'phone', label: 'Phone log' },
	{ tab: 'timeline', label: 'Timeline' },
	{ tab: 'device', label: 'Device' },
	{ tab: 'wire', label: 'Wire' },
	{ tab: 'components', label: 'Components' },
	{ tab: 'problems', label: 'Problems' },
	{ tab: 'events', label: 'Events' },
	{ tab: 'timers', label: 'Timers' },
	{ tab: 'calls', label: 'Calls' },
	{ tab: 'tests', label: 'Tests' },
	{ tab: 'debug', label: 'Debugger' },
	{ tab: 'report', label: 'Report' },
];

const CONSOLE_TABS = new Set<string>(TABS.map((entry) => entry.tab));

export type ConsoleProps = {
	session: Session;
	plugin: string;
	debug: Debugger;
	hidden: boolean;
	toggle: () => void;
	reveal: (line: number) => void;
};

function isTab(value: string): value is ConsoleTab {
	return CONSOLE_TABS.has(value);
}

/**
 * The panel under the editor: log output, problems, and the events, timers and calls a run reported.
 * @param props The session, whether the panel is collapsed, and how to toggle it or jump to a line.
 * @returns The console.
 */
export function Console(props: ConsoleProps) {
	const report = () => props.session.report;
	const hint = createHint();
	const counts = createMemo<Partial<Record<ConsoleTab, number>>>(() => ({
		log: list(report()?.logs).length,
		phone: props.session.phoneLog.length,
		problems: props.session.problems.filter((problem) => problem.severity !== 'info').length,
		events: list(report()?.events).length,
		timers: list(report()?.timers).length,
		calls: list(report()?.calls).length,
	}));
	const steps = createMemo(() => timeline(report(), props.session.happened));
	const openSheets = createMemo(() =>
		list(report()?.sheets).filter((sheet) => !sheet.closed && sheet.spec),
	);
	const openToasts = createMemo(() => props.session.toasts.map((shown) => shown.entry));
	const hasErrors = createMemo(() =>
		props.session.problems.some((problem) => problem.severity === 'error'),
	);
	const logText = createMemo(() => {
		const current = report();
		const lines = [...list(current?.logs)];

		if (current?.clipboard !== undefined && current?.clipboard !== null) {
			lines.push(`clipboard: ${current.clipboard}`);
		}

		return lines.length > 0 ? lines.join('\n') : 'print() and astral.log() output shows here.';
	});
	const reportText = createMemo(() => {
		const current = report();

		if (!current) {
			return '';
		}

		const { world: _world, ...rest } = current;

		return JSON.stringify(rest, null, 2);
	});
	const options = createMemo(() =>
		TABS.map(({ tab, label }) => ({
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
					value={props.session.consoleTab}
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
			<Show when={report()?.error}>
				{(error) => (
					<div class='error-banner'>
						<SdkText text={error()} />
					</div>
				)}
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
				<Switch fallback={<pre class='console-pre'>{reportText()}</pre>}>
					<Match when={props.session.consoleTab === 'log'}>
						<pre class='console-pre'>
							<SdkText text={logText()} />
						</pre>
						<For each={props.session.warnings}>
							{(warning) => <pre class='console-pre'>{warning}</pre>}
						</For>
					</Match>
					<Match when={props.session.consoleTab === 'phone'}>
						<For
							each={props.session.phoneLog}
							fallback={
								<div class='console-empty'>
									Push to a device to follow this plugin's log there.
								</div>
							}
						>
							{(entry) => (
								<Show
									when={entry.source}
									fallback={
										<pre class='console-pre phone-line'>{entry.text}</pre>
									}
								>
									{(source) => (
										<button
											class='problem-row phone-line'
											type='button'
											onClick={() => props.reveal(source())}
										>
											<span class='problem-line'>main.lua:{source()}</span>
											<span class='problem-message'>{entry.text}</span>
										</button>
									)}
								</Show>
							)}
						</For>
					</Match>
					<Match when={props.session.consoleTab === 'debug'}>
						<DebuggerPanel session={props.session} debug={props.debug} />
					</Match>
					<Match when={props.session.consoleTab === 'tests'}>
						<TestsPanel session={props.session} plugin={props.plugin} />
					</Match>
					<Match when={props.session.consoleTab === 'wire'}>
						<WireScreen />
					</Match>
					<Match when={props.session.consoleTab === 'components'}>
						<ComponentGallery />
					</Match>
					<Match when={props.session.consoleTab === 'device'}>
						<p class='console-muted'>
							Open sheets and toasts drawn from the node tree astral's core sends to
							Discord.
						</p>
						<For each={openSheets()} keyed={(sheet) => sheet.id}>
							{(sheet) => (
								<DevicePreview
									kind='sheet'
									spec={sheet().spec as JsonValue}
									label={`sheet ${sheet().id}`}
								/>
							)}
						</For>
						<For each={openToasts()} keyed={(toast) => toast.id}>
							{(toast) => (
								<DevicePreview
									kind='toast'
									spec={toast()}
									label={`toast ${toast().id}`}
								/>
							)}
						</For>
						<Show when={openSheets().length === 0 && openToasts().length === 0}>
							<div class='console-empty'>No sheet or toast is open.</div>
						</Show>
					</Match>
					<Match when={props.session.consoleTab === 'timeline'}>
						<For each={steps()} keyed={(step) => step.step}>
							{(step) => (
								<div class='timeline-step'>
									<div class='console-row'>
										<code>{step().label}</code>
										<span class='console-muted'>
											{step().step === 0
												? '0 ms'
												: `+${Math.round(step().at)} ms`}
										</span>
										<Show when={step().cost}>
											{(cost) => (
												<span
													class='console-muted timeline-cost'
													title='Time and Lua instructions the handler took in the sim'
												>
													{costText(cost())}
												</span>
											)}
										</Show>
									</div>
									<For
										each={step().entries}
										keyed={false}
										fallback={
											<div class='timeline-entry console-muted'>
												no visible effect
											</div>
										}
									>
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
										onClick={() => props.reveal(problem.line)}
									>
										<span class='problem-icon' />
										<span class='problem-line'>main.lua:{problem.line}</span>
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
									: 'six sample dispatches over 4.5 s into astral.Event.Gateway handlers'}
							</span>
							<label
								class='console-fire'
								data-variant='secondary'
								data-size='sm'
								title='A recording from cargo astral dev gateway record'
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
						<For each={list(report()?.gateway)} keyed={false}>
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
							each={list(report()?.events)}
							fallback={<div class='console-empty'>No events yet.</div>}
						>
							{(entry) => (
								<div class='console-row'>
									<code>{entry.event}</code>
									<Show
										when={entry.active}
										fallback={<span class='console-muted'>off</span>}
									>
										<button
											class='console-fire'
											type='button'
											data-variant='secondary'
											data-size='sm'
											onClick={() =>
												props.session.push({
													kind: 'event',
													index: entry.index,
												})
											}
										>
											Emit
										</button>
									</Show>
								</div>
							)}
						</For>
					</Match>
					<Match when={props.session.consoleTab === 'timers'}>
						<For
							each={list(report()?.timers)}
							fallback={<div class='console-empty'>No timers yet.</div>}
						>
							{(entry) => (
								<div class='console-row'>
									<code>
										{entry.repeating ? 'every' : 'after'} {entry.ms} ms
									</code>
									<span class='console-muted'>
										{entry.cancelled ? 'cancelled' : `fired ${entry.fired}×`}
									</span>
									<Show when={!entry.cancelled}>
										<button
											class='console-fire'
											type='button'
											data-variant='secondary'
											data-size='sm'
											onClick={() =>
												props.session.push({
													kind: 'timer',
													index: entry.index,
												})
											}
										>
											Fire now
										</button>
									</Show>
								</div>
							)}
						</For>
					</Match>
					<Match when={props.session.consoleTab === 'calls'}>
						<For
							each={list(report()?.calls)}
							fallback={<div class='console-empty'>No calls yet.</div>}
						>
							{(entry) => (
								<div class='console-row'>
									<code>{entry.call}</code>
									<span class='console-muted'>
										{JSON.stringify(entry.args ?? [])}
									</span>
								</div>
							)}
						</For>
					</Match>
				</Switch>
			</div>
		</section>
	);
}
