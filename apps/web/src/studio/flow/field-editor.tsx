import { For, Match, Show, Switch, createSignal } from 'solid-js';

import { Button } from '~/ui';

import {
	missingEdit,
	parentEntry,
	type Edit,
	type FieldView,
	type Missing,
	type ScopeValue,
} from './engine';

export type FieldEditorProps = {
	field: FieldView;
	values: ScopeValue[];
	edit: (...edits: Edit[]) => void;
};

type SelectEvent = Event & { currentTarget: HTMLSelectElement };
type InputEvent = Event & { currentTarget: HTMLInputElement };

const CUSTOM_LUA = '__lua';
const CURRENT_VALUE = '__current';

function TextControl(props: FieldEditorProps) {
	let input: HTMLInputElement | undefined;

	function insertValue(event: SelectEvent) {
		const code = event.currentTarget.value;

		event.currentTarget.value = '';

		if (!input) {
			return;
		}

		const at = input.selectionStart ?? input.value.length;

		props.edit({
			op: 'text',
			pointer: props.field.pointer,
			text: `${input.value.slice(0, at)}{${code}}${input.value.slice(at)}`,
		});
	}

	return (
		<div class='flow-inline'>
			<input
				ref={(element) => (input = element)}
				type='text'
				value={props.field.text}
				onChange={(event) =>
					props.edit({
						op: 'text',
						pointer: props.field.pointer,
						text: event.currentTarget.value,
					})
				}
			/>
			<Show when={props.values.length > 0}>
				<select
					class='flow-insert'
					aria-label='Insert a value'
					value=''
					onChange={insertValue}
				>
					<option value='' disabled>
						+ value
					</option>
					<For each={props.values} keyed={(value) => value.code}>
						{(value) => <option value={value().code}>{value().label}</option>}
					</For>
				</select>
			</Show>
		</div>
	);
}

function ChoiceControl(props: FieldEditorProps) {
	function choose(event: SelectEvent) {
		const value = event.currentTarget.value;

		props.edit(
			props.field.control === 'operator'
				? { op: 'name', pointer: props.field.pointer, name: value }
				: { op: 'set', pointer: props.field.pointer, lua: value },
		);
	}

	return (
		<select value={props.field.code} onChange={choose}>
			<Show when={!props.field.choices.some((choice) => choice.code === props.field.code)}>
				<option value={props.field.code}>{props.field.text}</option>
			</Show>
			<For each={props.field.choices} keyed={(choice) => choice.code}>
				{(choice) => <option value={choice().code}>{choice().label}</option>}
			</For>
		</select>
	);
}

function ValueControl(props: FieldEditorProps) {
	const [custom, setCustom] = createSignal(false);
	const known = () => props.values.some((value) => value.code === props.field.code);

	function choose(event: SelectEvent) {
		if (event.currentTarget.value === CUSTOM_LUA) {
			setCustom(true);

			return;
		}

		props.edit({ op: 'set', pointer: props.field.pointer, lua: event.currentTarget.value });
	}

	return (
		<Show
			when={!custom()}
			fallback={
				<>
					<input
						class='flow-code'
						type='text'
						value={props.field.code}
						onChange={(event: InputEvent) =>
							props.edit({
								op: 'set',
								pointer: props.field.pointer,
								lua: event.currentTarget.value,
							})
						}
					/>
					<button class='flow-link' type='button' onClick={() => setCustom(false)}>
						Pick a value
					</button>
				</>
			}
		>
			<select value={known() ? props.field.code : CURRENT_VALUE} onChange={choose}>
				<Show when={!known()}>
					<option value={CURRENT_VALUE}>{props.field.text}</option>
				</Show>
				<For each={props.values} keyed={(value) => value.code}>
					{(value) => <option value={value().code}>{value().label}</option>}
				</For>
				<option value='""'>Some text…</option>
				<option value={CUSTOM_LUA}>Write it in Lua…</option>
			</select>
		</Show>
	);
}

function AddOption(props: FieldEditorProps) {
	const addable = (): Missing[] => props.field.missing.filter((item) => item.mode !== 'unwrap');

	function add(event: SelectEvent) {
		const item = addable()[Number(event.currentTarget.value)];

		event.currentTarget.value = '';

		if (item) {
			props.edit(missingEdit(item));
		}
	}

	return (
		<Show when={props.field.control !== 'absent' && addable().length > 0}>
			<select class='flow-insert' aria-label='Add an option' value='' onChange={add}>
				<option value='' disabled>
					+ add {props.field.control === 'builder' ? 'a style' : 'an option'}
				</option>
				<For each={addable()} keyed={false}>
					{(item, index) => (
						<option value={String(index)} title={item().note}>
							{item().label}
						</option>
					)}
				</For>
			</select>
		</Show>
	);
}

/**
 * Edits one field of a Flow step: the control its kind calls for, then its nested fields and the options it can add.
 * @param props The field, the values in scope, and how to apply edits.
 * @returns The field editor.
 */
export function FieldEditor(props: FieldEditorProps) {
	const field = () => props.field;

	function remove() {
		const unwrap = field().missing.find((item) => item.mode === 'unwrap');

		props.edit(
			unwrap ? missingEdit(unwrap) : { op: 'remove', pointer: parentEntry(field().pointer) },
		);
	}

	return (
		<div
			class={[
				'flow-field',
				{ nested: field().control === 'group' || field().control === 'builder' },
			]}
		>
			<div class='flow-field-head'>
				<span class='flow-field-label' title={field().note}>
					{field().label}
				</span>
				<Show when={field().removable}>
					<button class='flow-link' type='button' title='Remove' onClick={remove}>
						Remove
					</button>
				</Show>
			</div>
			<Show when={field().note}>
				<p class='flow-note'>{field().note}</p>
			</Show>
			<Switch>
				<Match when={field().control === 'text'}>
					<TextControl {...props} />
				</Match>
				<Match when={field().control === 'number'}>
					<input
						type='number'
						value={field().text}
						onChange={(event) =>
							props.edit({
								op: 'set',
								pointer: field().pointer,
								lua: event.currentTarget.value || '0',
							})
						}
					/>
				</Match>
				<Match when={field().control === 'toggle'}>
					<label class='flow-toggle'>
						<input
							type='checkbox'
							checked={field().code === 'true'}
							onChange={(event) =>
								props.edit({
									op: 'set',
									pointer: field().pointer,
									lua: String(event.currentTarget.checked),
								})
							}
						/>{' '}
						{field().code === 'true' ? 'Yes' : 'No'}
					</label>
				</Match>
				<Match when={field().control === 'choice' || field().control === 'operator'}>
					<ChoiceControl {...props} />
				</Match>
				<Match when={field().control === 'color'}>
					<div class='flow-inline'>
						<input
							type='color'
							value={field().text.slice(0, 7)}
							onChange={(event) =>
								props.edit({
									op: 'text',
									pointer: field().pointer,
									text: event.currentTarget.value.toUpperCase(),
								})
							}
						/>
						<input
							type='text'
							value={field().text}
							onChange={(event) =>
								props.edit({
									op: 'text',
									pointer: field().pointer,
									text: event.currentTarget.value,
								})
							}
						/>
					</div>
				</Match>
				<Match when={field().control === 'name'}>
					<input
						type='text'
						value={field().text}
						onChange={(event) =>
							props.edit({
								op: 'name',
								pointer: field().pointer,
								name: event.currentTarget.value.replace(/[^\w]/g, '_') || 'value',
							})
						}
					/>
				</Match>
				<Match when={field().control === 'value'}>
					<ValueControl {...props} />
				</Match>
				<Match when={field().control === 'absent'}>
					<For each={field().missing} keyed={(item) => item.pointer}>
						{(item) => (
							<Button
								variant='secondary'
								size='sm'
								title={item().note}
								onClick={() => props.edit(missingEdit(item()))}
							>
								Add {item().label.toLowerCase()}
							</Button>
						)}
					</For>
				</Match>
				<Match when={field().control === 'flag'}>
					<span class='flow-flag'>On</span>
				</Match>
				<Match when={field().control === 'steps'}>
					<span class='flow-note'>Steps shown in the flow.</span>
				</Match>
			</Switch>
			<Show when={field().fields.length > 0}>
				<div
					class={[
						'flow-subfields',
						{ sentence: field().control === 'compare' || field().control === 'logic' },
					]}
				>
					<For each={field().fields} keyed={(child) => child.pointer}>
						{(child) => (
							<FieldEditor field={child()} values={props.values} edit={props.edit} />
						)}
					</For>
				</div>
			</Show>
			<AddOption {...props} />
		</div>
	);
}
