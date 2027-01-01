import { For, Show, createEffect, createMemo, createSignal, flush, onSettled } from 'solid-js';

import type { Session } from './session';

import { callText } from './activity';
import { SilencePanel } from './debugging/silence-panel';
import { type RecentFrame, callsOfFrame, frameAge } from './sim/frame-scrub';

import { Button } from '~/ui';
import {
	type Moment,
	type PastScreen,
	causeText,
	joinMoments,
	type Chain,
	momentTime,
	refreshAdvice,
	shortValue,
	stepBar,
	stepTime,
} from './journal';

const REFRESH_MS = 500;

type HistoryPanelProps = {
	session: Session;
	title: string;
	reveal: (line: number) => void;
	showFlow: () => void;
};

/**
 * Everything that happened on the phone, each with the screen it led to.
 * @param props The session, the addon's name for saved scenarios, and how to jump to a line or to the flow.
 * @returns The panel.
 */
export function HistoryPanel(props: HistoryPanelProps) {
	const [moments, setMoments] = createSignal<Moment[]>([]);
	const [chosen, setChosen] = createSignal<number | null>(null);
	const [past, setPast] = createSignal<PastScreen | null>(null);
	const [from, setFrom] = createSignal(0);
	const control = props.session.control;
	const shown = () => (control.phone.past ? past() : null);
	const newestFirst = createMemo(() => moments().toReversed());
	const [chain, setChain] = createSignal<Chain | null>(null);
	const steps = () => chain()?.steps ?? [];
	const origin = createMemo(() => moments().find((moment) => moment.id === chain()?.origin));
	const calledRefresh = createMemo(() =>
		steps().some((step) => step.kind === 'call' && step.text.startsWith('ui.refresh')),
	);

	async function follow() {
		const id = chosen();
		const found = id === null ? null : await control.chain(id).catch(() => null);

		if (id === chosen()) {
			setChain(found);
		}
	}

	async function refresh() {
		if (!control.phone.on || document.hidden) {
			return;
		}

		if (scrubbed() === null) {
			setRecent(control.phone.recentFrames());
		}

		void follow();
		const known = moments();
		const last = known.at(-1)?.id ?? 0;
		const listed = await control.journal(Math.max(0, last - 1)).catch(() => null);

		if (!listed) {
			return;
		}

		const newest = listed.at(-1)?.id ?? 0;

		setMoments(newest < last ? [] : joinMoments(known, listed));
	}

	const wanted = createMemo(() => {
		const place = props.session.place;

		return place && 'moment' in place
			? moments().find((moment) => moment.id === place.moment)
			: undefined;
	});

	createEffect(wanted, (moment) => {
		if (!moment) {
			return;
		}

		props.session.place = null;
		void look(moment);
		requestAnimationFrame(() =>
			panel?.querySelector('.history-moment.chosen')?.scrollIntoView({ block: 'nearest' }),
		);
	});

	let panel: HTMLDivElement | undefined;
	let looking = 0;

	async function look(moment: Moment) {
		setScrubbed(null);
		looking += 1;
		const asked = looking;

		setChosen(moment.id);
		flush();
		void follow();
		const screen = await control.look(moment.id);

		if (asked === looking) {
			setPast(screen);
		}
	}

	const [recent, setRecent] = createSignal<RecentFrame[]>([]);
	const [scrubbed, setScrubbed] = createSignal<number | null>(null);
	const scrubbedCalls = createMemo(() => {
		const index = scrubbed();

		return index === null ? [] : callsOfFrame(recent(), index, control.activity.entries);
	});

	function scrub(index: number) {
		const frame = recent()[index];

		if (frame) {
			setChosen(null);
			setPast(null);
			setScrubbed(index);
			control.phone.recall(frame.frame);
		}
	}

	function leave() {
		setScrubbed(null);
		setChosen(null);
		setPast(null);
		control.phone.recall(null);
	}

	async function save() {
		props.session.deviceNotice = await props.session.saveScenario(props.title, from());
	}

	async function saveTest() {
		props.session.deviceNotice = await props.session.savePluginTest(props.title, from());
	}

	onSettled(() => {
		void refresh();
		const timer = setInterval(() => void refresh(), REFRESH_MS);

		return () => {
			clearInterval(timer);
			control.phone.recall(null);
		};
	});

	return (
		<div class='history-panel' ref={(element) => (panel = element)}>
			<div class='console-row history-actions'>
				<Show
					when={shown() || scrubbed() !== null}
					fallback={<span class='console-muted'>Pick a moment to see its screen.</span>}
				>
					<Button size='sm' onClick={leave}>
						Back to now
					</Button>
				</Show>
				<button
					class='console-fire'
					type='button'
					data-variant='secondary'
					data-size='sm'
					title='Start the saved scenario at what happens next'
					onClick={() => setFrom(moments().at(-1)?.id ?? 0)}
				>
					{from() > 0 ? 'Recording, start again' : 'Record from here'}
				</button>
				<button
					class='console-fire history-save'
					type='button'
					data-variant='secondary'
					data-size='sm'
					title='A file that whizzler astral e2e runs on a phone or in CI'
					onClick={() => void save()}
				>
					Save as scenario
				</button>
				<button
					class='console-fire history-save'
					type='button'
					data-variant='secondary'
					data-size='sm'
					title='A plugin test that replays these gateway events and checks the calls the addon made'
					onClick={() => void saveTest()}
				>
					Save as test
				</button>
			</div>
			<Show when={recent().length > 1}>
				<label class='history-scrubber'>
					<span class='console-muted'>Last 10 s</span>
					<input
						type='range'
						min={0}
						max={recent().length - 1}
						step={1}
						value={scrubbed() ?? recent().length - 1}
						aria-label='Frame shown on the phone'
						onInput={(event) => scrub(event.currentTarget.valueAsNumber)}
					/>
					<span class='console-muted'>
						{scrubbed() === null ? 'now' : frameAge(recent(), scrubbed() ?? 0)}
					</span>
				</label>
				<Show when={scrubbed() !== null}>
					<div class='history-moment chosen'>
						<For
							each={scrubbedCalls()}
							fallback={
								<div class='timeline-entry console-muted'>
									No Lua calls in this frame.
								</div>
							}
						>
							{(call) => (
								<div class='timeline-entry'>
									<span class='timeline-kind timeline-call'>call</span>
									<code>{callText(call)}</code>
								</div>
							)}
						</For>
					</div>
				</Show>
			</Show>
			<For
				each={newestFirst()}
				keyed={(moment) => moment.id}
				fallback={<div class='console-empty'>Nothing happened yet.</div>}
			>
				{(moment) => (
					<div class={['history-moment', { chosen: moment().id === chosen() }]}>
						<button
							type='button'
							class='console-row history-row'
							aria-pressed={moment().id === chosen() ? 'true' : 'false'}
							onClick={() => void look(moment())}
						>
							<span class='console-muted history-time'>{momentTime(moment())}</span>
							<span class='history-title'>{causeText(moment().cause)}</span>
							<Show when={moment().changed > 0}>
								<span class='console-muted'>{moment().changed} changed</span>
							</Show>
						</button>
						<Show when={moment().id === chosen() && shown()}>
							{(screen) => (
								<>
									<SilencePanel
										control={control}
										source={props.session.source}
										moment={moment().id}
										reveal={props.reveal}
									/>
									<Button
										variant='secondary'
										size='sm'
										onClick={() => {
											props.showFlow();
											void props.session.flowWay.follow(
												moment().id,
												props.session.source,
											);
										}}
									>
										Follow it in Flow
									</Button>
									<Show when={origin()}>
										{(cause) => (
											<button
												type='button'
												class='silence-line'
												onClick={() => void look(cause())}
											>
												Set off by: {causeText(cause().cause)}
											</button>
										)}
									</Show>
									<For each={steps()}>
										{(step) => (
											<div
												class='timeline-entry chain-step'
												style={{ '--depth': step.depth }}
											>
												<span
													class={[
														'timeline-kind',
														`timeline-${step.kind}`,
													]}
												>
													{step.kind}
												</span>
												<code>{step.text}</code>
												<span class='console-muted chain-time'>
													{stepTime(step)}
												</span>
												<Show when={stepBar(steps(), step)}>
													{(bar) => (
														<span class='chain-bar'>
															<span style={bar()} />
														</span>
													)}
												</Show>
											</div>
										)}
									</For>
									<Show when={calledRefresh() && screen().refreshed}>
										{(refreshed) => (
											<div class='timeline-entry'>
												<span class='timeline-kind'>refresh</span>
												<span>
													{refreshAdvice(refreshed()).text}{' '}
													<Show when={refreshAdvice(refreshed()).call}>
														{(call) => <code>{call()}</code>}
													</Show>
												</span>
											</div>
										)}
									</Show>
									<For each={screen().changes}>
										{(change) => (
											<div class='timeline-entry'>
												<span class='timeline-kind'>{change.kind}</span>
												<code>
													{change.label}
													<For each={Object.entries(change.props ?? {})}>
														{([name, [before, after]]) => (
															<span class='history-change'>
																{name}: {shortValue(before)} →{' '}
																{shortValue(after)}
															</span>
														)}
													</For>
												</code>
											</div>
										)}
									</For>
									<Show when={screen().count > screen().changes.length}>
										<div class='timeline-entry console-muted'>
											and {screen().count - screen().changes.length} more
										</div>
									</Show>
								</>
							)}
						</Show>
					</div>
				)}
			</For>
		</div>
	);
}
