import { For, Show, createSignal, onCleanup } from 'solid-js';

import type { SimulatedPhone } from '~/studio/engine/phone';
import type { Session } from '~/studio/session';
import { Button, Switch } from '~/ui';

import {
	type Crash,
	type HuntReport,
	type HuntedTest,
	describeAttempt,
	hasMadeUpAnswer,
	hunt,
} from './hunt';
import { huntsQuietly, quietCrashes, setHuntsQuietly } from './quiet-hunt';
import { ShortenedAddon } from './shorten-panel';
import { ruleFiles } from './test-files';
import { PHONE_TEST_FILE, TEST_FILE } from './test-store';

type HuntPanelProps = { session: Session; plugin: string };

const LARGEST_SEED = 1_000_000;

const causeOf = ({ failure }: Crash) => `${failure.stage} ${failure.line} ${failure.message}`;

/**
 * Tries events, messages and settings on a second phone until the addon fails, and lists the shortest way to each
 * failure.
 * @param props The session and the id of its addon.
 * @returns The panel.
 */
export function HuntPanel(props: HuntPanelProps) {
	const [report, setReport] = createSignal<HuntReport>();
	const [hunting, setHunting] = createSignal(false);
	const [problem, setProblem] = createSignal<string>();
	let spare: SimulatedPhone | undefined;

	function letGo() {
		spare?.stop();
		spare = undefined;
	}

	function stop() {
		setHunting(false);
		letGo();
	}

	onCleanup(letGo);

	async function start() {
		setHunting(true);
		setProblem(undefined);
		setReport(undefined);

		try {
			const { phone, plugin } = await props.session.control.spare();

			spare = phone;

			await hunt(
				phone,
				plugin,
				Math.floor(Math.random() * LARGEST_SEED),
				(found) => {
					if (phone === spare) {
						setReport(found);
					}

					return phone === spare;
				},
				{ tests: ruleFiles(props.session.files) },
			);
		} catch (error) {
			if (hunting()) {
				setProblem((error as Error).message);
			}
		} finally {
			stop();
		}
	}

	async function play(crash: Crash) {
		await props.session.control.phone.tool('phone_hunt', {
			command: 'replay',
			plugin: props.plugin,
			attempt: crash.attempt,
		});
	}

	async function keepTest(crash: Crash) {
		const { text, on_phone } = (await props.session.control.phone.tool('phone_hunt', {
			command: 'test',
			attempt: crash.attempt,
			problem: crash.failure.message,
		})) as HuntedTest;

		props.session.keepFile(on_phone ? PHONE_TEST_FILE : TEST_FILE, text);
	}

	const found = (crash: () => Crash, doubtful = false) => (
		<div class={['tests-result', { failed: !doubtful }]}>
			<div class='console-row'>
				<strong>
					{crash().failure.stage === 'rule' || crash().failure.line === null
						? `The ${crash().failure.stage}`
						: `Line ${crash().failure.line}`}
				</strong>
				<Button variant='secondary' size='sm' onClick={() => void play(crash())}>
					Play on the phone
				</Button>
				<Show when={!doubtful && crash().failure.stage !== 'rule'}>
					<Button
						variant='secondary'
						size='sm'
						title={
							hasMadeUpAnswer(crash().attempt)
								? `Replaces ${PHONE_TEST_FILE}`
								: 'Replaces the test file above'
						}
						onClick={() => void keepTest(crash())}
					>
						Save as test
					</Button>
				</Show>
			</div>
			<pre class='console-pre tests-error'>{crash().failure.message}</pre>
			<Show when={hasMadeUpAnswer(crash().attempt)}>
				<p class='console-muted'>
					The answer from the web is made up. The real server may never send it.
				</p>
			</Show>
			<ol class='console-muted'>
				<For each={describeAttempt(crash().attempt)}>{(step) => <li>{step}</li>}</For>
			</ol>
			<Show when={!doubtful && crash().failure.stage !== 'rule'}>
				<ShortenedAddon session={props.session} crash={crash()} />
			</Show>
		</div>
	);

	return (
		<div class='tests-crawl'>
			<div class='tests-head'>
				<span>Bug finder</span>
				<Button
					variant='secondary'
					size='sm'
					disabled={!props.session.control.phone.on}
					onClick={() => (hunting() ? stop() : void start())}
				>
					{hunting() ? 'Stop' : 'Find bugs'}
				</Button>
			</div>
			<Switch
				label='Look for bugs while I think'
				description='After an edit, a second phone nobody sees tries the addon until you type again or leave this tab. It rests on battery and while the computer is busy.'
				checked={huntsQuietly()}
				onCheckedChange={setHuntsQuietly}
			/>
			<Show when={problem()}>
				{(text) => <pre class='console-pre tests-error'>{text()}</pre>}
			</Show>
			<Show when={report()}>
				{(found) => (
					<p class='console-muted'>
						{found().trials} tries, {found().taken} of {found().ways} ways through the
						code taken, {found().crashes.length}{' '}
						{found().crashes.length === 1 ? 'bug' : 'bugs'} found
					</p>
				)}
			</Show>
			<For each={report()?.crashes ?? quietCrashes()} keyed={causeOf}>
				{(crash) => found(crash)}
			</For>
			<Show when={report()?.unrepeated.length}>
				<p class='console-muted'>
					These failed once, but not when the same steps were done again. The cause may be
					the time or something from outside the addon.
				</p>
			</Show>
			<For each={report()?.unrepeated ?? []} keyed={causeOf}>
				{(crash) => found(crash, true)}
			</For>
			<Show when={!hunting() && (report()?.missed.length ?? 0) > 0 && report()}>
				{(found) => (
					<details>
						<summary class='console-muted'>Ways never taken</summary>
						<pre class='console-pre'>
							{found()
								.missed.map(
									(way) => `${way.line}: ${way.text} was never ${way.side}`,
								)
								.join('\n')}
						</pre>
					</details>
				)}
			</Show>
		</div>
	);
}
