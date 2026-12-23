import { For, Show, createSignal } from 'solid-js';
import { sideloadTools } from 'virtual:astral-sideload-tools';

import { ExternalIcon } from '~/ui/icons';
import { Segmented } from '~/ui';

import {
	type Answers,
	type RouteLink,
	type RouteStep,
	type Tool,
	TOOL_NAMES,
	sideloadRoute,
} from './sideload-routes';
import { appManagers } from './install-links';

type Question<Key extends keyof Answers> = {
	key: Key;
	label: string;
	options: { value: Answers[Key]; label: string }[];
};
type AnyQuestion = { [Key in keyof Answers]: Question<Key> }[keyof Answers];
type StepProps = { step: RouteStep };
type OutsideLinkProps = { link: RouteLink };

const QUESTIONS: AnyQuestion[] = [
	{
		key: 'ios',
		label: 'Which iOS version?',
		options: [
			{ value: 'supported', label: 'iOS 18 or newer' },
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

const MOST_COMMON: Answers = { ios: 'supported', computer: 'desktop', certificate: 'no' };

function toolLabel(tool: Tool): string {
	const version = sideloadTools[tool];

	return version ? `${TOOL_NAMES[tool]} ${version}` : TOOL_NAMES[tool];
}

/** A link that leaves the site, marked as one. */
function OutsideLink(props: OutsideLinkProps) {
	return (
		<a class='route-link' href={props.link.href}>
			<span>{props.link.label}</span>
			<ExternalIcon />
		</a>
	);
}

/** One step: what to do, then the pages it needs and the button that adds astral's source. */
function Step(props: StepProps) {
	const manager = () =>
		props.step.source &&
		appManagers.find(({ name }) => name === TOOL_NAMES[props.step.source as Tool]);

	return (
		<li>
			<h4>{props.step.title}</h4>
			<p>{props.step.body}</p>
			<Show when={props.step.links ?? manager()}>
				<div class='route-links'>
					<For each={props.step.links ?? []}>{(link) => <OutsideLink link={link} />}</For>
					<Show when={manager()}>
						{(app) => (
							<a
								class='pkg-dl'
								href={app().href}
								data-variant='secondary'
								data-size='sm'
							>
								<img class='pkg-app-icon' src={app().icon} alt='' />
								<span>Add to {app().name}</span>
							</a>
						)}
					</Show>
				</div>
			</Show>
		</li>
	);
}

/**
 * Asks about the iPhone, a computer and a certificate, then shows the one way to install that fits.
 * @returns The section.
 */
export function SideloadGuide() {
	const [answers, setAnswers] = createSignal(MOST_COMMON);
	const route = () => sideloadRoute(answers());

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

			<div class='route' aria-live='polite'>
				<div class='route-head'>
					<div class='plat-head'>
						<h3>{route().title}</h3>
						<Show when={route().tool}>
							{(tool) => <span class='plat-tag'>{toolLabel(tool())}</span>}
						</Show>
					</div>
					<p>{route().detail}</p>
				</div>
				<ol class='route-steps'>
					<For each={route().steps}>{(step) => <Step step={step} />}</For>
				</ol>
				<Show when={route().errors.length > 0}>
					<div class='route-errors'>
						<h4>If you see an error</h4>
						<dl>
							<For each={route().errors}>
								{(error) => (
									<div>
										<dt>{error.shown}</dt>
										<dd>
											{error.meaning}
											<Show when={error.link}>
												{(link) => (
													<>
														{' '}
														<OutsideLink link={link()} />
													</>
												)}
											</Show>
										</dd>
									</div>
								)}
							</For>
						</dl>
					</div>
				</Show>
			</div>
		</section>
	);
}
