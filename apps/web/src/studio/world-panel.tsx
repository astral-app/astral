import { For, Show, createMemo, createSignal, onSettled } from 'solid-js';

import { CrowdControls } from './crowd-controls';
import { ObjectPanel } from './objects/object-panel';
import type { PhoneControl } from './phone-control';

import { Button } from '~/ui';

export type WorldPerson = {
	id: string;
	name: string;
	bot: boolean;
	status: string | null;
	tie: number;
};

export type WorldMessage = { id: string; author: string; name: string; content: string };

/** Who and what the simulated Discord holds, as its panel needs it. */
export type WorldFacts = {
	me: string;
	channel: string;
	channels: { id: string; name: string }[];
	voice?: string | null;
	people: WorldPerson[];
	messages: WorldMessage[];
	roles?: { id: string; name: string }[];
	viewingAs?: string[] | null;
};

const STATES = [
	{ value: '', label: 'The astral server' },
	{ value: 'empty', label: 'New account, no servers' },
	{ value: 'huge', label: 'Huge server' },
	{ value: 'moderator', label: 'You are a moderator' },
	{ value: 'muted', label: 'Muted server' },
	{ value: 'blocked', label: 'Someone is blocked' },
	{ value: 'locked', label: 'No permission to write' },
];
const STATUSES = ['online', 'idle', 'dnd', 'offline'];
const TIES = ['none', 'friend', 'blocked', 'requested'];
const TIE_LABELS = ['Not a friend', 'Friend', 'Blocked', 'Sent you a request'];
const TEXT = 'text';
const PARTS = [
	{ value: TEXT, label: 'Text', words: true },
	{ value: 'picture', label: 'Picture', words: true },
	{ value: 'album', label: 'Several pictures', words: true },
	{ value: 'spoiler', label: 'Picture marked as a spoiler', words: true },
	{ value: 'video', label: 'Video', words: true },
	{ value: 'voice', label: 'Voice message', words: false },
	{ value: 'sticker', label: 'Sticker', words: false },
	{ value: 'poll', label: 'Poll', words: true },
	{ value: 'file', label: 'File', words: true },
	{ value: 'link', label: 'Link with a preview', words: true },
	{ value: 'forward', label: 'Forwarded message', words: false },
	{ value: 'joined', label: 'Notice: joined', words: false },
	{ value: 'boosted', label: 'Notice: boosted the server', words: false },
	{ value: 'pinned', label: 'Notice: pinned a message', words: false },
];
const REFRESH_MS = 1000;
const AIRHORN = '2';
const TIMEOUT_MINUTES = 10;
const REACTION = '👍';

/**
 * Acts as the other people on the simulated Discord and sets the state it starts in.
 * @param props The phone.
 * @returns The panel.
 */
export function WorldPanel(props: { control: PhoneControl }) {
	const [facts, setFacts] = createSignal<WorldFacts | null>(null);
	const [chosen, setChosen] = createSignal('');
	const [text, setText] = createSignal('');
	const [part, setPart] = createSignal(TEXT);
	const [target, setTarget] = createSignal<{ message: string; editing: boolean } | null>(null);
	const [problem, setProblem] = createSignal<string | null>(null);
	const [loadingPackage, setLoadingPackage] = createSignal(false);

	async function loadPackage(input: HTMLInputElement) {
		const file = input.files?.[0];
		input.value = '';

		if (!file) {
			return;
		}

		setLoadingPackage(true);

		try {
			await props.control.loadDataPackage(file);
			setProblem(null);
		} catch (error) {
			setProblem(`Failed to read the data package ${file.name}: ${(error as Error).message}`);
		} finally {
			setLoadingPackage(false);
		}
	}
	const others = createMemo(() =>
		(facts()?.people ?? [])
			.filter((person) => person.id !== facts()?.me)
			.toSorted((left, right) => left.name.localeCompare(right.name)),
	);
	const person = createMemo(
		() => others().find((candidate) => candidate.id === chosen()) ?? others()[0],
	);
	const place = createMemo(
		() => facts()?.channels.find((channel) => channel.id === facts()?.channel)?.name,
	);

	async function refresh() {
		setFacts(await props.control.world().catch(() => null));
	}

	const voiceChannel = () => facts()?.voice ?? undefined;

	async function act(
		kind: string,
		fields: Record<string, string | number | boolean> = {},
		user = '',
	) {
		try {
			const done = await props.control.act({
				user: user || (person()?.id ?? ''),
				kind,
				...fields,
			});

			setProblem(null);
			await refresh();

			return done;
		} catch (error) {
			setProblem((error as Error).message);

			return null;
		}
	}

	async function send() {
		const content = text().trim();
		const aimed = target();

		const isText = part() === TEXT || Boolean(aimed?.editing);

		if (isText && !content) {
			return;
		}

		setText('');
		setTarget(null);

		if (aimed?.editing) {
			await act('edit', { message: aimed.message, content });

			return;
		}

		const reply = aimed?.message ?? '';

		await (isText
			? act('message', { content, reply })
			: act('share', { part: part(), content, reply }));
	}

	const takesWords = () =>
		Boolean(target()?.editing) ||
		PARTS.some((candidate) => candidate.value === part() && candidate.words);

	async function join() {
		const id = await act('join', { name: text().trim() });

		setText('');

		if (typeof id === 'string') {
			setChosen(id);
		}
	}

	onSettled(() => {
		void refresh();

		const timer = setInterval(() => void refresh(), REFRESH_MS);

		return () => clearInterval(timer);
	});

	return (
		<div class='world-panel'>
			<div class='console-row'>
				<label class='world-field'>
					<span class='console-muted'>Starts as</span>
					<select
						class='pg-input'
						value={props.control.scene}
						onChange={(event) => props.control.setScene(event.currentTarget.value)}
					>
						<For each={STATES}>
							{(state) => <option value={state.value}>{state.label}</option>}
						</For>
					</select>
				</label>
				<Show
					when={props.control.dataPackage}
					fallback={
						<label
							class='console-fire world-package'
							data-variant='secondary'
							data-size='sm'
							title='Start from your Discord data package (Settings > Data & Privacy > Request data). It is read in this browser and never uploaded.'
						>
							{loadingPackage() ? 'Reading…' : 'Load data package'}
							<input
								type='file'
								accept='.zip,application/zip'
								hidden
								onChange={(event) => void loadPackage(event.currentTarget)}
							/>
						</label>
					}
				>
					{(loaded) => (
						<>
							<label class='world-field'>
								<span class='console-muted'>Server</span>
								<select
									class='pg-input'
									aria-label='Data package server'
									value={loaded().server ?? ''}
									onChange={(event) =>
										void props.control
											.choosePackageServer(event.currentTarget.value || null)
											.catch((error: Error) => setProblem(error.message))
									}
								>
									<For each={loaded().servers}>
										{(server) => (
											<option value={server.id}>
												{server.name} · {server.messages} of your messages
											</option>
										)}
									</For>
								</select>
							</label>
							<Button
								variant='secondary'
								size='sm'
								onClick={() => props.control.forgetDataPackage()}
							>
								Use the astral server
							</Button>
						</>
					)}
				</Show>
			</div>
			<ObjectPanel control={props.control} />
			<CrowdControls control={props.control} />
			<Show
				when={person()}
				fallback={<div class='console-empty'>There is nobody else on this Discord.</div>}
			>
				{(acting) => (
					<>
						<div class='console-row'>
							<label class='world-field'>
								<span class='console-muted'>Act as</span>
								<select
									class='pg-input'
									value={acting().id}
									onChange={(event) => setChosen(event.currentTarget.value)}
								>
									<For each={others()} keyed={(entry) => entry.id}>
										{(entry) => (
											<option value={entry().id}>{entry().name}</option>
										)}
									</For>
								</select>
							</label>
							<select
								class='pg-input'
								aria-label='Status'
								value={acting().status ?? 'offline'}
								onChange={(event) =>
									void act('presence', { status: event.currentTarget.value })
								}
							>
								<For each={STATUSES}>
									{(status) => <option value={status}>{status}</option>}
								</For>
							</select>
							<select
								class='pg-input'
								aria-label='Friendship'
								value={TIES[acting().tie] ?? 'none'}
								onChange={(event) =>
									void act('tie', { tie: event.currentTarget.value })
								}
							>
								<For each={TIES}>
									{(tie, index) => (
										<option value={tie}>{TIE_LABELS[index()]}</option>
									)}
								</For>
							</select>
							<Button
								variant='secondary'
								size='sm'
								onClick={() => void act('timeout', { minutes: TIMEOUT_MINUTES })}
							>
								Time out
							</Button>
							<Button variant='secondary' size='sm' onClick={() => void act('leave')}>
								Leave
							</Button>
							<Button variant='secondary' size='sm' onClick={() => void act('ban')}>
								Ban
							</Button>
						</div>
						<form
							class='console-row'
							onSubmit={(event) => {
								event.preventDefault();
								void send();
							}}
						>
							<select
								class='pg-input'
								aria-label='What to send'
								value={part()}
								disabled={target()?.editing}
								onChange={(event) => setPart(event.currentTarget.value)}
							>
								<For each={PARTS}>
									{(choice) => (
										<option value={choice.value}>{choice.label}</option>
									)}
								</For>
							</select>
							<input
								class='pg-input world-text'
								aria-label='Message'
								disabled={!takesWords()}
								placeholder={`Message #${place() ?? ''} as ${acting().name}`}
								value={text()}
								onInput={(event) => setText(event.currentTarget.value)}
							/>
							<Show when={target()}>
								{(aimed) => (
									<button
										type='button'
										class='world-target'
										title='Cancel'
										onClick={() => setTarget(null)}
									>
										{aimed().editing ? 'Editing' : 'Replying'} ×
									</button>
								)}
							</Show>
							<Button variant='primary' size='sm' type='submit'>
								{target()?.editing ? 'Save' : 'Send'}
							</Button>
							<Button
								variant='secondary'
								size='sm'
								onClick={() => void act('typing')}
							>
								Type
							</Button>
							<Button variant='secondary' size='sm' onClick={() => void join()}>
								Someone joins
							</Button>
						</form>
						<Show when={voiceChannel()}>
							{(voice) => (
								<div class='console-row'>
									<span class='console-muted'>Voice</span>
									<Button
										variant='secondary'
										size='sm'
										onClick={() => void act('voice', { voice: voice() })}
									>
										Join voice
									</Button>
									<Button
										variant='secondary'
										size='sm'
										onClick={() =>
											void act('voice', { voice: voice(), stream: true })
										}
									>
										Go Live
									</Button>
									<Button
										variant='secondary'
										size='sm'
										onClick={() => void act('speak', { speaking: true })}
									>
										Speak
									</Button>
									<Button
										variant='secondary'
										size='sm'
										onClick={() => void act('speak', { speaking: false })}
									>
										Go quiet
									</Button>
									<Button
										variant='secondary'
										size='sm'
										title='Plays an airhorn from the soundboard'
										onClick={() => void act('sound', { sound: AIRHORN })}
									>
										Airhorn
									</Button>
									<Button
										variant='secondary'
										size='sm'
										title='Asks to speak on a stage'
										onClick={() => void act('raiseHand')}
									>
										Raise hand
									</Button>
									<Button
										variant='secondary'
										size='sm'
										onClick={() => void act('voice', { voice: '' })}
									>
										Leave voice
									</Button>
									<Button
										variant='secondary'
										size='sm'
										title='Rings your phone in a direct message'
										onClick={() => void act('ring')}
									>
										Call you
									</Button>
									<Button
										variant='secondary'
										size='sm'
										title='Join as yourself and Go Live: sends select protocol through voice gateway hooks'
										onClick={() =>
											void act(
												'voice',
												{ voice: voice(), stream: true },
												facts()?.me ?? '',
											)
										}
									>
										You call and Go Live
									</Button>
								</div>
							)}
						</Show>
					</>
				)}
			</Show>
			<Show when={problem()}>{(error) => <pre class='console-pre'>{error()}</pre>}</Show>
			<For each={facts()?.messages ?? []} keyed={(message) => message.id}>
				{(message) => (
					<div class='console-row'>
						<strong>{message().name}</strong>
						<span class='world-content'>{message().content || 'No text'}</span>
						<Button
							variant='secondary'
							size='sm'
							onClick={() =>
								void act('react', { message: message().id, emoji: REACTION })
							}
						>
							{REACTION}
						</Button>
						<Button
							variant='secondary'
							size='sm'
							onClick={() => setTarget({ message: message().id, editing: false })}
						>
							Reply
						</Button>
						<Button
							variant='secondary'
							size='sm'
							onClick={() => {
								setText(message().content);
								setTarget({ message: message().id, editing: true });
							}}
						>
							Edit
						</Button>
						<Button
							variant='secondary'
							size='sm'
							onClick={() =>
								void act('delete', { message: message().id }, message().author)
							}
						>
							Delete
						</Button>
					</div>
				)}
			</For>
		</div>
	);
}
