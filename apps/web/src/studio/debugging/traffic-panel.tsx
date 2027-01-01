import { For, Show, createSignal, onSettled } from 'solid-js';

import type { Exchange, KeptAnswer } from '~/studio/engine/rust/phone-har.gen';
import type { PhoneControl } from '~/studio/phone-control';
import { Button } from '~/ui';

import { isSameRequest } from './kept-answers';

const LOOK_MS = 1000;
const OK_STATUS = 200;
const UNCHANGED_STATUS = 304;
const INDENT = 2;

type TrafficPanelProps = { control: PhoneControl };

function pretty(text: string): string {
	try {
		return JSON.stringify(JSON.parse(text), null, INDENT);
	} catch {
		return text;
	}
}

/**
 * Lists what the addon asked servers, and lets the author change an answer for every later request.
 * @param props The phone that runs the addon.
 * @returns The requests and the answer being edited.
 */
export function TrafficPanel(props: TrafficPanelProps) {
	const [seen, setSeen] = createSignal<Exchange[]>([]);
	const [draft, setDraft] = createSignal<KeptAnswer | undefined>(undefined);
	const kept = () => props.control.answers;
	const isKept = (request: Exchange | KeptAnswer) =>
		kept().some((answer) => isSameRequest(answer, request));

	async function look() {
		if (!props.control.phone.on) {
			return;
		}

		const next = await props.control.traffic().catch(() => seen());

		if (next[0]?.id !== seen()[0]?.id || next.length !== seen().length) {
			setSeen(next);
		}
	}

	async function edit(request: Exchange) {
		const known = kept().find((answer) => isSameRequest(answer, request));
		const full =
			request.status === UNCHANGED_STATUS
				? (seen().find(
						(earlier) =>
							isSameRequest(earlier, request) && earlier.status !== UNCHANGED_STATUS,
					) ?? request)
				: request;
		const body = known?.body ?? (await props.control.trafficBody(full.id)) ?? '';

		setDraft({
			method: request.method,
			url: request.url,
			status: known?.status ?? (full.status || OK_STATUS),
			body: pretty(body),
		});
	}

	function change(part: Partial<KeptAnswer>) {
		setDraft((answer) => answer && { ...answer, ...part });
	}

	function keep(answer: KeptAnswer) {
		const others = kept().filter((known) => !isSameRequest(known, answer));

		void props.control.answerWith([...others, answer]).catch(() => undefined);
		setDraft(undefined);
	}

	function remove(answer: KeptAnswer) {
		void props.control
			.answerWith(kept().filter((known) => !isSameRequest(known, answer)))
			.catch(() => undefined);
		setDraft(undefined);
	}

	onSettled(() => {
		void look();
		const timer = setInterval(() => void look(), LOOK_MS);

		return () => clearInterval(timer);
	});

	return (
		<div class='traffic-panel'>
			<Show when={draft()}>
				{(answer) => (
					<form
						class='traffic-answer'
						onSubmit={(event) => {
							event.preventDefault();
							keep(answer());
						}}
					>
						<p>
							<code>
								{answer().method} {answer().url}
							</code>
						</p>
						<label>
							Status{' '}
							<input
								class='pg-input'
								type='number'
								min={100}
								max={599}
								value={answer().status}
								onInput={(event) =>
									change({
										status: event.currentTarget.valueAsNumber || OK_STATUS,
									})
								}
							/>
						</label>
						<textarea
							class='pg-input'
							aria-label='The answer'
							rows={10}
							spellcheck={false}
							value={answer().body}
							onInput={(event) => change({ body: event.currentTarget.value })}
						/>
						<div class='debugger-controls'>
							<Button type='submit' variant='primary' size='sm'>
								Always answer this
							</Button>
							<Show when={isKept(answer())}>
								<Button
									variant='secondary'
									size='sm'
									onClick={() => remove(answer())}
								>
									Use the real answer
								</Button>
							</Show>
							<Button
								variant='secondary'
								size='sm'
								onClick={() => setDraft(undefined)}
							>
								Cancel
							</Button>
						</div>
					</form>
				)}
			</Show>
			<Show when={kept().length > 0}>
				<section>
					<h4>Your answers</h4>
					<For each={kept()}>
						{(answer) => (
							<div class='console-row'>
								<button
									type='button'
									class='traffic-request'
									onClick={() =>
										setDraft({ ...answer, body: pretty(answer.body) })
									}
								>
									<code>
										{answer.status} {answer.method} {answer.url}
									</code>
								</button>
								<button
									type='button'
									class='debugger-stop'
									aria-label={`Use the real answer for ${answer.url}`}
									onClick={() => remove(answer)}
								>
									Remove
								</button>
							</div>
						)}
					</For>
				</section>
			</Show>
			<For
				each={seen()}
				fallback={
					<p class='console-muted'>
						No requests yet. Each one the addon makes shows up here, and you can change
						its answer.
					</p>
				}
			>
				{(request) => (
					<div class='console-row'>
						<button
							type='button'
							class='traffic-request'
							disabled={!request.is_text}
							title={
								request.is_text ? 'Change the answer' : 'This answer is not text'
							}
							onClick={() => void edit(request)}
						>
							<code>
								{request.error ?? request.status} {request.method} {request.url}
							</code>
						</button>
						<span class='console-muted'>
							{request.took} ms{isKept(request) ? ', your answer' : ''}
						</span>
					</div>
				)}
			</For>
		</div>
	);
}
