import { For, Show, createSignal, onCleanup, onSettled } from 'solid-js';

import type { Session } from '~/studio/session';
import { Button } from '~/ui';
import {
	type ModelAvailability,
	type OfflineSession,
	ADDON_HELP,
	offlineAvailability,
	offlinePrompt,
	startOfflineSession,
} from './offline-model';
import { searchApi } from './pair-tools';

type Exchange = { question: string; answer: string };

const STATE_TEXT: Record<ModelAvailability, string> = {
	unavailable:
		'This browser has no on-device model. Chrome on a desktop with the built-in AI model answers here without a network or a key.',
	downloadable: 'The on-device model downloads once, then answers without a network.',
	downloading: 'The on-device model is downloading.',
	available: 'Answers come from a model on this computer; nothing leaves it.',
};

/**
 * Questions about the addon answered by the browser's on-device model, with the API reference and the source as context.
 * @param props The session whose addon and API it answers about.
 * @returns The panel.
 */
export function AskPanel(props: { session: Session }) {
	const [state, setState] = createSignal<ModelAvailability>();
	const [loaded, setLoaded] = createSignal<number>();
	const [question, setQuestion] = createSignal('');
	const [exchanges, setExchanges] = createSignal<Exchange[]>([]);
	const [working, setWorking] = createSignal<AbortController | null>(null);
	const [problem, setProblem] = createSignal<string>();
	let model: OfflineSession | undefined;

	onSettled(() => {
		void offlineAvailability().then(setState);
	});
	onCleanup(() => {
		working()?.abort();
		model?.destroy();
	});

	async function ensureModel(signal: AbortSignal): Promise<OfflineSession> {
		model ??= await startOfflineSession({
			system: ADDON_HELP,
			progress: (fraction) => setLoaded(fraction),
			signal,
		});
		setState('available');
		setLoaded(undefined);

		return model;
	}

	function answerSoFar(text: string) {
		setExchanges((kept) => [...kept.slice(0, -1), { ...kept[kept.length - 1], answer: text }]);
	}

	async function ask() {
		const asked = question().trim();

		if (!asked || working()) {
			return;
		}

		const controller = new AbortController();
		setWorking(controller);
		setProblem(undefined);
		setQuestion('');
		setExchanges((kept) => [...kept, { question: asked, answer: '' }]);

		try {
			const session = await ensureModel(controller.signal);
			const prompt = offlinePrompt(
				asked,
				searchApi(props.session.entries.values(), asked),
				props.session.source,
				props.session.problems,
			);
			let text = '';

			for await (const chunk of session.promptStreaming(prompt, {
				signal: controller.signal,
			})) {
				text += chunk;
				answerSoFar(text);
			}
		} catch (error) {
			if (!controller.signal.aborted) {
				setProblem(error instanceof Error ? error.message : String(error));
			}
		} finally {
			setWorking(null);
		}
	}

	return (
		<div class='history-panel pair'>
			<p class='console-muted'>
				{state()
					? STATE_TEXT[state() ?? 'unavailable']
					: 'Checking for an on-device model…'}
			</p>
			<Show when={loaded() !== undefined}>
				<progress max={1} value={loaded()} aria-label='Model download' />
			</Show>
			<For each={exchanges()}>
				{(exchange) => (
					<div class='pair-step'>
						<pre class='pair-text'>{exchange.question}</pre>
						<pre class='pair-text' data-kind='answer'>
							{exchange.answer || '…'}
						</pre>
					</div>
				)}
			</For>
			<Show when={problem()}>
				{(message) => <pre class='console-pre tests-error'>{message()}</pre>}
			</Show>
			<div class='console-row'>
				<input
					class='pg-input'
					placeholder='Ask about the API or why this addon fails'
					value={question()}
					disabled={state() === 'unavailable'}
					onInput={(event) => setQuestion(event.currentTarget.value)}
					onKeyDown={(event) => event.key === 'Enter' && void ask()}
				/>
				<Show
					when={working()}
					fallback={
						<Button
							variant='secondary'
							size='sm'
							disabled={state() === 'unavailable' || !question().trim()}
							onClick={() => void ask()}
						>
							{state() === 'downloadable' ? 'Download and ask' : 'Ask'}
						</Button>
					}
				>
					{(controller) => (
						<Button variant='secondary' size='sm' onClick={() => controller().abort()}>
							Stop
						</Button>
					)}
				</Show>
			</div>
		</div>
	);
}
