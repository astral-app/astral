import { For, Show, createSignal } from 'solid-js';

import type { Session } from '~/studio/session';

import { phoneSnapshot } from '~/studio/sim/phone-canvas';

import { type PairStep, PAIR_MODEL, pairClient, pairOnPlugin } from './pair';
import { runReport, searchApi } from './pair-tools';

const KEY_STORAGE = 'astral.studio.anthropic-key';
const SCREEN_WIDTH = 320;
const SETTLE_MS = 600;

function settle(): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
}

function StepView(props: { step: PairStep }) {
	return (
		<div class='pair-step' data-kind={props.step.kind}>
			<pre class='pair-text'>{props.step.text}</pre>
			<Show when={props.step.image}>
				{(image) => <img class='pair-screen' src={image()} alt='The sim screen' />}
			</Show>
		</div>
	);
}

/**
 * Claude as a pair in the studio: it writes the plugin against the API manifest, runs it in the sim and fixes what fails.
 * @param props.session The studio session whose editor and sim it works in.
 * @returns The panel.
 */
export function PairPanel(props: { session: Session }) {
	const [key, setKey] = createSignal(localStorage.getItem(KEY_STORAGE) ?? '');
	const [request, setRequest] = createSignal('');
	const [steps, setSteps] = createSignal<PairStep[]>([]);
	const [working, setWorking] = createSignal<AbortController | null>(null);

	function saveKey(value: string) {
		setKey(value);
		localStorage.setItem(KEY_STORAGE, value);
	}

	async function run(source: string): Promise<string> {
		await props.session.runSource(source);
		await settle();
		await props.session.checked;

		return runReport(
			props.session.problems,
			props.session.control.problem,
			props.session.control.notes.map((line) => line.text),
		);
	}

	async function evaluate(code: string): Promise<string> {
		try {
			return await props.session.control.evalShapes(code);
		} catch (error) {
			return `error: ${(error as Error).message}`;
		}
	}

	async function start() {
		const before = props.session.source;
		const controller = new AbortController();
		setWorking(controller);
		setSteps([{ kind: 'reply', text: request() }]);

		try {
			const result = await pairOnPlugin(pairClient(key()), request(), before, {
				search: (query) => searchApi(props.session.entries.values(), query),
				run,
				screen: () => phoneSnapshot(SCREEN_WIDTH),
				evaluate,
				step: (step) => setSteps((all) => [...all, step]),
				signal: controller.signal,
			});

			if (result && result !== props.session.source) {
				await props.session.runSource(result);
			}
		} catch (error) {
			const message = controller.signal.aborted ? 'Stopped.' : (error as Error).message;
			setSteps((all) => [...all, { kind: 'error', text: message }]);
		} finally {
			setWorking(null);
		}
	}

	return (
		<div class='history-panel pair'>
			<div class='console-row'>
				<input
					class='pair-key'
					type='password'
					placeholder='Anthropic API key'
					autocomplete='off'
					title='Kept in this browser only; requests go straight to Anthropic'
					value={key()}
					onInput={(event) => saveKey(event.currentTarget.value)}
				/>
				<span class='pair-model'>{PAIR_MODEL}</span>
			</div>
			<textarea
				class='pair-request'
				rows={3}
				placeholder='Describe a plugin: "Add a button to every message that copies its link"'
				value={request()}
				onInput={(event) => setRequest(event.currentTarget.value)}
				onKeyDown={(event) => {
					if (event.key === 'Enter' && (event.metaKey || event.ctrlKey) && !working()) {
						event.preventDefault();
						void start();
					}
				}}
			/>
			<div class='console-row'>
				<Show
					when={working()}
					fallback={
						<button
							class='console-fire'
							type='button'
							data-variant='primary'
							data-size='sm'
							disabled={!key() || !request().trim()}
							onClick={() => void start()}
						>
							Write it
						</button>
					}
				>
					{(controller) => (
						<button
							class='console-fire'
							type='button'
							data-size='sm'
							onClick={() => controller().abort()}
						>
							Stop
						</button>
					)}
				</Show>
			</div>
			<For each={steps()}>{(step) => <StepView step={step} />}</For>
		</div>
	);
}
