import { Match, Switch, For } from 'solid-js';

import type { Control as ControlSpec } from './engine';

type ControlProps = {
	control: ControlSpec;
	value: unknown;
	label: string;
	// UNKNOWN: node values are untyped Lua literals from the engine.
	change: (value: unknown) => void;
};

/**
 * A node value as input text.
 * @param value An untyped Lua literal from the engine.
 * @returns The text, empty for nil and tables.
 */
// UNKNOWN: node values are untyped Lua literals from the engine.
function text(value: unknown): string {
	if (typeof value === 'string') {
		return value;
	}

	if (typeof value === 'number' || typeof value === 'boolean') {
		return String(value);
	}

	return '';
}

/**
 * An inline editor for one node value: a checkbox, a select, a number or a text field.
 * @param props The control's spec, its current value, an accessible label and the change callback.
 * @returns The input.
 */
export function Control(props: ControlProps) {
	const shown = () => props.value ?? props.control.default;

	return (
		<Switch
			fallback={
				<input
					class={['graph-control', { code: props.control.type === 'code' }]}
					type='text'
					spellcheck={false}
					aria-label={props.label}
					placeholder={props.control.type === 'code' ? 'nil' : ''}
					value={text(shown())}
					onInput={(event) => props.change(event.currentTarget.value)}
				/>
			}
		>
			<Match when={props.control.type === 'boolean'}>
				<input
					class='graph-control graph-check'
					type='checkbox'
					aria-label={props.label}
					checked={Boolean(shown())}
					onChange={(event) => props.change(event.currentTarget.checked)}
				/>
			</Match>
			<Match when={props.control.type === 'select'}>
				<select
					class='graph-control'
					aria-label={props.label}
					value={text(shown())}
					onChange={(event) => props.change(event.currentTarget.value)}
				>
					<For each={props.control.options ?? []}>
						{(option) => <option value={option}>{option}</option>}
					</For>
				</select>
			</Match>
			<Match when={props.control.type === 'number'}>
				<input
					class='graph-control'
					type='number'
					aria-label={props.label}
					value={Number(shown())}
					onInput={(event) => props.change(Number(event.currentTarget.value))}
				/>
			</Match>
		</Switch>
	);
}
