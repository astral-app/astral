import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';

import type { PhoneControl } from '~/studio/phone-control';
import { Button } from '~/ui';

import { type Callback, type Told, silenceText } from './silence';

type SilencePanelProps = {
	control: PhoneControl;
	source: string;
	moment: number;
	reveal: (line: number) => void;
};

function callbackText({ line, call, subject }: Callback): string {
	return `Line ${line}: ${call}${subject ? ` ${subject}` : ''}`;
}

/**
 * Asks why one of the addon's callbacks did nothing at a moment, and says where it stopped.
 * @param props The phone, the addon's source, the moment and how to jump to a line.
 * @returns The question and its answer.
 */
export function SilencePanel(props: SilencePanelProps) {
	const [callbacks, setCallbacks] = createSignal<Callback[]>([]);
	const [chosen, setChosen] = createSignal(0);
	const [told, setTold] = createSignal<Told[]>([]);
	const [missed, setMissed] = createSignal<string[]>([]);
	const [asking, setAsking] = createSignal(false);
	const callback = createMemo(() => callbacks()[chosen()]);

	async function ask(about: Callback) {
		setAsking(true);
		setTold([]);
		setMissed([]);

		try {
			const explained = await props.control.whySilent(about, props.moment);

			setTold(silenceText(explained.silence));
			setMissed(explained.missed);
		} catch (error) {
			setTold([{ text: (error as Error).message }]);
		} finally {
			setAsking(false);
		}
	}

	onSettled(() => {
		void props.control
			.callbacks(props.source)
			.then(setCallbacks)
			.catch(() => undefined);
	});

	return (
		<Show when={callback()}>
			{(about) => (
				<div class='silence'>
					<div class='console-row'>
						<strong>Why didn't my code run?</strong>
						<select
							class='pg-input'
							aria-label='The code to ask about'
							onChange={(event) => {
								setChosen(event.currentTarget.selectedIndex);
								setTold([]);
								setMissed([]);
							}}
						>
							<For each={callbacks()}>
								{(entry) => <option>{callbackText(entry)}</option>}
							</For>
						</select>
						<Button
							variant='secondary'
							size='sm'
							disabled={asking()}
							onClick={() => void ask(about())}
						>
							{asking() ? 'Trying it again…' : 'Explain'}
						</Button>
					</div>
					<div role='status'>
						<For each={told()}>
							{(sentence) => (
								<p>
									{sentence.text}
									<Show when={sentence.line}>
										{(line) => (
											<button
												class='silence-line'
												type='button'
												onClick={() => props.reveal(line())}
											>
												Show line {line()}
											</button>
										)}
									</Show>
								</p>
							)}
						</For>
						<Show when={missed().length > 0}>
							<p class='console-muted'>
								The second phone could not repeat: {missed().join(', ')}.
							</p>
						</Show>
					</div>
				</div>
			)}
		</Show>
	);
}
