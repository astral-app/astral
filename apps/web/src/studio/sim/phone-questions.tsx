import './phone-questions.css';

import { For, Match, Show, Switch, createSignal } from 'solid-js';

import type { PhoneControl, PhoneQuestion } from '~/studio/phone-control';

type QuestionProps<Kind extends PhoneQuestion['kind']> = {
	question: Extract<PhoneQuestion, { kind: Kind }>;
	control: PhoneControl;
};

const PICKERS: Record<string, string> = {
	date: 'date',
	time: 'time',
	datetime: 'datetime-local',
};
const MINUTE_MS = 60_000;

function localText(moment: number, mode: string): string {
	const shifted = new Date(moment - new Date(moment).getTimezoneOffset() * MINUTE_MS);
	const [day, time] = shifted.toISOString().slice(0, 16).split('T');

	return mode === 'date' ? day : mode === 'time' ? time : `${day}T${time}`;
}

function momentOf(text: string, mode: string): number {
	const today = localText(Date.now(), 'date');
	const full = mode === 'date' ? `${text}T00:00` : mode === 'time' ? `${today}T${text}` : text;

	return new Date(full).getTime();
}

function AlertQuestion(props: QuestionProps<'alert'>) {
	return (
		<div class='alert'>
			<div class='alert-title'>{props.question.title}</div>
			<div class='alert-message'>{props.question.message}</div>
			<div class='alert-buttons'>
				<For each={props.question.buttons}>
					{(button) => (
						<button
							class='alert-button'
							type='button'
							onClick={() => props.control.answer(null)}
						>
							{button}
						</button>
					)}
				</For>
			</div>
		</div>
	);
}

function TextQuestion(props: QuestionProps<'text'>) {
	const [text, setText] = createSignal(props.question.value);

	return (
		<form
			class='alert'
			onSubmit={(event) => {
				event.preventDefault();
				props.control.answer({ value: text() });
			}}
		>
			<div class='alert-title'>{props.question.title}</div>
			<input
				class='alert-field'
				aria-label={props.question.title}
				maxlength={props.question.maximum}
				value={text()}
				onInput={(event) => setText(event.currentTarget.value)}
				autofocus
			/>
			<div class='alert-buttons'>
				<button
					class='alert-button'
					type='button'
					onClick={() => props.control.answer({ value: null })}
				>
					Cancel
				</button>
				<button class='alert-button' type='submit'>
					Save
				</button>
			</div>
		</form>
	);
}

function DateQuestion(props: QuestionProps<'date'>) {
	const mode = () => String(props.question.spec.mode ?? 'date');
	const bound = (name: string) => {
		const moment = props.question.spec[name];

		return typeof moment === 'number' ? localText(moment, mode()) : undefined;
	};
	const [text, setText] = createSignal(bound('initial') ?? localText(Date.now(), mode()));

	return (
		<form
			class='alert'
			onSubmit={(event) => {
				event.preventDefault();
				props.control.answer({ picked: momentOf(text(), mode()) });
			}}
		>
			<div class='alert-title'>{String(props.question.spec.title || 'Pick a date')}</div>
			<input
				class='alert-field'
				type={PICKERS[mode()]}
				aria-label='Date'
				min={bound('minimum')}
				max={bound('maximum')}
				value={text()}
				onInput={(event) => setText(event.currentTarget.value)}
				required
			/>
			<div class='alert-buttons'>
				<button
					class='alert-button'
					type='button'
					onClick={() => props.control.answer({ picked: null })}
				>
					Cancel
				</button>
				<button class='alert-button' type='submit'>
					Done
				</button>
			</div>
		</form>
	);
}

function FileQuestion(props: QuestionProps<'file'>) {
	const accepted = () => props.question.extensions.map((extension) => `.${extension}`).join();

	return (
		<div class='alert'>
			<div class='alert-title'>Choose a file</div>
			<div class='alert-message'>The addon asked for a file from this phone.</div>
			<input
				class='alert-file'
				type='file'
				aria-label='File'
				accept={accepted()}
				onChange={(event) => {
					const file = event.currentTarget.files?.[0];

					if (file) {
						void props.control.answerFile(file);
					}
				}}
			/>
			<div class='alert-buttons'>
				<button
					class='alert-button'
					type='button'
					onClick={() => props.control.answer(null)}
				>
					Cancel
				</button>
			</div>
		</div>
	);
}

/**
 * The system dialogs the phone shows over Discord: alerts, text fields, date and file pickers.
 * @param props The phone's controller.
 * @returns The open dialog, if any.
 */
export function PhoneQuestions(props: { control: PhoneControl }) {
	const asked = <Kind extends PhoneQuestion['kind']>(kind: Kind) => {
		const question = props.control.question;

		return question?.kind === kind
			? (question as Extract<PhoneQuestion, { kind: Kind }>)
			: undefined;
	};

	return (
		<Show when={props.control.question}>
			<div class='backdrop center'>
				<Switch>
					<Match when={asked('alert')}>
						{(question) => (
							<AlertQuestion question={question()} control={props.control} />
						)}
					</Match>
					<Match when={asked('text')}>
						{(question) => (
							<TextQuestion question={question()} control={props.control} />
						)}
					</Match>
					<Match when={asked('date')}>
						{(question) => (
							<DateQuestion question={question()} control={props.control} />
						)}
					</Match>
					<Match when={asked('file')}>
						{(question) => (
							<FileQuestion question={question()} control={props.control} />
						)}
					</Match>
				</Switch>
			</div>
		</Show>
	);
}
