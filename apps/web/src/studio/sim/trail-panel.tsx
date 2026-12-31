import { For, Show, createEffect, createMemo, createSignal } from 'solid-js';

import {
	type ShownWord,
	type StudioPlace,
	type Trail,
	type TrailLink,
	type WordQuestion,
	editorPlace,
	linkText,
	momentOf,
	sourceText,
	wordsOf,
} from '~/studio/word-trail';

const MOST_WORDS = 40;

export type TrailTools = {
	/** The addon in the editor. */
	plugin: string;
	cameFrom: (question: WordQuestion) => Promise<Trail | null>;
	open: (place: StudioPlace) => void;
};

type LineLinkProps = { tools: TrailTools; line: Trail['line'] };

function LineLink(props: LineLinkProps) {
	const place = () => editorPlace(props.tools.plugin, props.line);

	return (
		<Show when={place()}>
			{(found) => (
				<button class='trail-place' type='button' onClick={() => props.tools.open(found())}>
					{found().path}:{found().line}
				</button>
			)}
		</Show>
	);
}

function TrailStep(props: {
	tools: TrailTools;
	link: TrailLink;
	follow: (question: WordQuestion) => void;
}) {
	return (
		<li>
			<span>
				{linkText(props.link)}
				{props.link.times > 1 ? ` (${props.link.times} times)` : ''}
			</span>
			<LineLink tools={props.tools} line={props.link.line} />
			<code>{props.link.text}</code>
			<Show when={!props.link.sure}>
				<em>The word could also have come from another text below.</em>
			</Show>
			<Show when={props.link.beside.length > 0}>
				<div class='trail-beside'>
					Together with
					<For each={props.link.beside}>
						{(other) => (
							<button
								type='button'
								title={sourceText(other.source)}
								onClick={() =>
									props.follow({
										asked: 'note',
										note: other.note,
										word: other.text,
									})
								}
							>
								{other.text}
							</button>
						)}
					</For>
				</div>
			</Show>
		</li>
	);
}

/**
 * Says where a word on the screen came from, one step after the other.
 * @param props The node, its text, the word that was clicked, and how to ask the phone and open a place.
 * @returns The words to choose from and the way back from the chosen one.
 */
export function TrailPanel(props: {
	node: number;
	text: string;
	word: ShownWord | undefined;
	tools: TrailTools;
}) {
	const [chosen, setChosen] = createSignal<ShownWord | undefined>();
	const [trail, setTrail] = createSignal<Trail | null>(null);
	const [problem, setProblem] = createSignal('');
	const words = createMemo(() => wordsOf(props.text).slice(0, MOST_WORDS));
	let asked = 0;

	async function follow(question: WordQuestion) {
		asked += 1;
		const current = asked;
		const answer = await props.tools.cameFrom(question).catch((error: unknown) => {
			if (current === asked) {
				setProblem((error as Error).message);
			}

			return null;
		});

		if (current === asked) {
			setTrail(answer);
		}
	}

	function choose(word: ShownWord) {
		setProblem('');
		setChosen(word);
		void follow({ asked: 'shown', node: props.node, text: props.text, ...word });
	}

	createEffect(
		() => props.word,
		(word) => {
			setTrail(null);

			if (word) {
				choose(word);
			} else {
				setChosen(undefined);
			}
		},
	);

	return (
		<section class='trail' aria-label='Where this text came from'>
			<h4>Where this text came from</h4>
			<div class='trail-words'>
				<For each={words()}>
					{(word) => (
						<button
							type='button'
							aria-pressed={
								chosen()?.before === word.before && chosen()?.word === word.word
									? 'true'
									: 'false'
							}
							onClick={() => choose(word)}
						>
							{word.word}
						</button>
					)}
				</For>
			</div>
			<Show when={!chosen()}>
				<p>Choose a word to see every step back to its source.</p>
			</Show>
			<Show when={problem()}>
				<p role='alert'>{problem()}</p>
			</Show>
			<Show when={trail()}>
				{(found) => (
					<ol>
						<For each={found().links}>
							{(link) => (
								<TrailStep
									tools={props.tools}
									link={link}
									follow={(question) => void follow(question)}
								/>
							)}
						</For>
						<li class='trail-source'>
							<b>{sourceText(found().source)}</b>
							<Show when={momentOf(found().source)}>
								{(moment) => (
									<button
										class='trail-place'
										type='button'
										onClick={() => props.tools.open(moment())}
									>
										Show in History
									</button>
								)}
							</Show>
							<LineLink tools={props.tools} line={found().line} />
							<Show when={found().text}>
								<code>{found().text}</code>
							</Show>
						</li>
					</ol>
				)}
			</Show>
		</section>
	);
}
