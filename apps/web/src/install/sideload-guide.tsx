import { For, createSignal, onSettled } from 'solid-js';

import { Segmented } from '~/ui';

import { currentNews, fetchSignerNews, today } from './signer-news';
import { type Answers, type SideloadRoute, sideloadRoute } from './sideload-routes';
import { RouteCard } from './route-card';

type Question<Key extends keyof Answers> = {
	key: Key;
	label: string;
	options: { value: Answers[Key]; label: string }[];
};
type AnyQuestion = { [Key in keyof Answers]: Question<Key> }[keyof Answers];

const QUESTIONS: AnyQuestion[] = [
	{
		key: 'ios',
		label: 'Which iOS version?',
		options: [
			{ value: 'newest', label: 'iOS 27+' },
			{ value: 'supported', label: 'iOS 18–26' },
			{ value: 'older', label: 'Older' },
		],
	},
	{
		key: 'computer',
		label: 'Do you have a computer?',
		options: [
			{ value: 'desktop', label: 'Mac or PC' },
			{ value: 'linux', label: 'Linux' },
			{ value: 'none', label: 'No' },
		],
	},
	{
		key: 'certificate',
		label: 'Do you have a paid signing certificate?',
		options: [
			{ value: 'no', label: 'No' },
			{ value: 'yes', label: 'Yes' },
		],
	},
];

const MOST_COMMON: Answers = { ios: 'newest', computer: 'desktop', certificate: 'no' };

/**
 * Asks about the iPhone, a computer and a certificate, then shows the one way to install that fits.
 * @returns The section.
 */
export function SideloadGuide() {
	const [answers, setAnswers] = createSignal(MOST_COMMON);
	const [news, setNews] = createSignal<Awaited<ReturnType<typeof fetchSignerNews>>>([]);
	const route = (): SideloadRoute => {
		const chosen = sideloadRoute(answers());

		return {
			...chosen,
			errors: [...currentNews(news(), chosen.tool, today()), ...chosen.errors],
		};
	};

	onSettled(() => {
		void fetchSignerNews().then(setNews);
	});

	function pick(key: keyof Answers, value: string | null) {
		if (value) {
			setAnswers((current) => ({ ...current, [key]: value }));
		}
	}

	return (
		<section class='guide' id='sideload' aria-labelledby='guide-heading'>
			<div class='section-head'>
				<h2 id='guide-heading'>Install on an iPhone</h2>
				<p>For an iPhone without a jailbreak. Three answers, one way to do it.</p>
			</div>

			<div class='guide-questions'>
				<For each={QUESTIONS}>
					{(question) => (
						<div class='guide-question'>
							<p>{question.label}</p>
							<Segmented
								aria-label={question.label}
								options={question.options}
								value={answers()[question.key]}
								onValueChange={(value) => pick(question.key, value)}
							/>
						</div>
					)}
				</For>
			</div>

			<RouteCard route={route()} />
		</section>
	);
}
