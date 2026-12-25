import { For, onCleanup, Repeat } from 'solid-js';

import { elementName } from '~/studio/elements/element-picks';
import { restyling, setRestyling } from '~/studio/sim/inspecting';
import type { ElementRule, Theme } from '~/studio/theme';
import { Button, Switch } from '~/ui';

import { edit } from './editable';
import { ColorInput, Field, Range, RemoveButton, Section } from './parts';

type ElementRulesProps = { theme: Theme };
type RuleProps = {
	rule: ElementRule;
	onSet: (key: string, value: unknown) => void;
	onRemove: () => void;
};
type Slider = {
	key: string;
	label: string;
	unset: number;
	min: number;
	max: number;
	step: number;
};

/** How many rules astral reads from a theme. */
export const MAX_RULES = 64;

const COLOURS = [
	{ key: 'background', label: 'Background', unset: '#2B2D31' },
	{ key: 'text_color', label: 'Text', unset: '#DBDEE1' },
	{ key: 'border_color', label: 'Border', unset: '#5865F2' },
];
const SLIDERS: Slider[] = [
	{ key: 'radius', label: 'Corners', unset: 0, min: 0, max: 64, step: 1 },
	{ key: 'text_scale', label: 'Text size', unset: 1, min: 0.5, max: 3, step: 0.05 },
	{ key: 'padding', label: 'Space inside', unset: 0, min: 0, max: 64, step: 1 },
	{ key: 'margin', label: 'Space around', unset: 0, min: 0, max: 64, step: 1 },
	{ key: 'opacity', label: 'Opacity', unset: 1, min: 0, max: 1, step: 0.05 },
];

function numberIn(value: unknown, unset: number): number {
	const first: unknown = Array.isArray(value) ? value[0] : value;

	return typeof first === 'number' ? first : unset;
}

function Rule(props: RuleProps) {
	const isSet = (key: string) => props.rule[key] !== undefined;

	return (
		<div class='element-rule' data-element={props.rule.id}>
			<header class='element-rule-head'>
				<span class='builder-label'>
					{elementName(props.rule.id)} <code class='builder-meta'>{props.rule.id}</code>
				</span>
				<RemoveButton
					label={`Remove the rule for ${elementName(props.rule.id)}`}
					onClick={() => props.onRemove()}
				/>
			</header>
			<For each={COLOURS}>
				{(colour) => (
					<Field
						label={colour.label}
						changed={isSet(colour.key)}
						reset={() => props.onSet(colour.key, undefined)}
					>
						<ColorInput
							label={colour.label}
							value={String(props.rule[colour.key] ?? colour.unset)}
							onChange={(value) => props.onSet(colour.key, value)}
						/>
					</Field>
				)}
			</For>
			<For each={SLIDERS}>
				{(slider) => (
					<Field
						label={slider.label}
						changed={isSet(slider.key)}
						reset={() => props.onSet(slider.key, undefined)}
					>
						<Range
							label={slider.label}
							min={slider.min}
							max={slider.max}
							step={slider.step}
							value={numberIn(props.rule[slider.key], slider.unset)}
							onChange={(value) => props.onSet(slider.key, value)}
						/>
					</Field>
				)}
			</For>
			<Switch
				label='Hide it'
				checked={props.rule.hidden === true}
				onCheckedChange={(on) => props.onSet('hidden', on || undefined)}
			/>
		</div>
	);
}

/**
 * The theme's rules for single elements: pick one on the phone, then set its colours, corners and sizes.
 * @param props The theme, a store made by `editable`.
 * @returns The section.
 */
export function ElementRules(props: ElementRulesProps) {
	onCleanup(() => setRestyling(false));

	function set(index: number, key: string, value: unknown) {
		edit(props.theme, (theme) => {
			if (value === undefined) {
				delete theme.elements[index][key];
			} else {
				theme.elements[index][key] = value;
			}
		});
	}

	return (
		<Section
			title='Single elements'
			help='Change one thing, such as the message box or a tab, and leave the rest alone.'
			meta={
				props.theme.elements.length > 0
					? `${props.theme.elements.length} of ${MAX_RULES}`
					: ''
			}
			wide
		>
			<Button
				class='builder-add'
				variant={restyling() ? 'primary' : 'secondary'}
				size='sm'
				aria-pressed={restyling() ? 'true' : 'false'}
				disabled={props.theme.elements.length >= MAX_RULES}
				onClick={() => setRestyling(!restyling())}
			>
				{restyling() ? 'Tap something on the phone…' : 'Pick on the phone'}
			</Button>
			<div class='element-rules'>
				<Repeat count={props.theme.elements.length}>
					{(index) => (
						<Rule
							rule={props.theme.elements[index]}
							onSet={(key, value) => set(index, key, value)}
							onRemove={() =>
								edit(props.theme, (theme) => theme.elements.splice(index, 1))
							}
						/>
					)}
				</Repeat>
			</div>
		</Section>
	);
}
