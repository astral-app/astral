import { For, Show } from 'solid-js';

import type { WhyChange, WhySource, WhyStep } from '~/playground/why';

const COLOR = /^#[0-9a-f]{8}$/i;
const MAX_VALUE_TEXT = 160;
const STUDIO = 'studio.';

function valueText(value: unknown): string {
	if (value === null || value === undefined) {
		return 'not set';
	}

	const text = typeof value === 'string' ? value : JSON.stringify(value);

	return text.length > MAX_VALUE_TEXT ? `${text.slice(0, MAX_VALUE_TEXT)}…` : text;
}

function Value(props: { value: unknown }) {
	const color = () =>
		typeof props.value === 'string' && COLOR.test(props.value) ? props.value : undefined;

	return (
		<code>
			<Show when={color()}>
				{(shown) => <i class='why-color' style={{ background: shown() }} />}
			</Show>
			{valueText(props.value)}
		</code>
	);
}

function sourceText({ addon, way }: WhySource): string {
	return `${addon.startsWith(STUDIO) ? 'Your plugin' : addon} · ${way}`;
}

function Sources(props: { by: WhySource[] }) {
	return (
		<Show when={props.by.length > 0} fallback={<span class='why-by'>astral itself</span>}>
			<For each={props.by}>
				{(source) => <span class='why-by'>{sourceText(source)}</span>}
			</For>
		</Show>
	);
}

function Change(props: { change: WhyChange }) {
	return (
		<li>
			<b>{props.change.property}</b>
			<div class='why-values'>
				<Value value={props.change.from} />
				<span aria-label='to'>→</span>
				<Value value={props.change.to} />
			</div>
			<Sources by={props.change.by} />
		</li>
	);
}

/**
 * Says which addon added or changed a node and the ones around it, from what to what.
 * @param props What the phone answered, from the node outwards.
 * @returns The explanation.
 */
export function WhyPanel(props: { steps: WhyStep[] }) {
	return (
		<section class='why'>
			<h4>Why is this here</h4>
			<Show
				when={props.steps.length > 0}
				fallback={<p>Discord drew this, and no addon changed it.</p>}
			>
				<For each={props.steps}>
					{(step) => (
						<div class='why-step'>
							<div class='why-node'>
								{step.added ? 'Added' : 'Changed'} {step.kind}
								<Show when={step.identifier}>
									{(identifier) => <code>{identifier()}</code>}
								</Show>
							</div>
							<Show when={step.added}>
								<Sources by={step.by} />
							</Show>
							<ul>
								<For each={step.changes}>
									{(change) => <Change change={change} />}
								</For>
							</ul>
						</div>
					)}
				</For>
			</Show>
		</section>
	);
}
