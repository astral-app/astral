import { Field, FieldDescription, FieldError, FieldLabel } from '@ui-sdk/solid/field';
import { Input, InputClear, InputGroup } from '@ui-sdk/solid/input';
import { Show, omit, type ComponentProps } from 'solid-js';
import type { JSX } from '@solidjs/web';

import { XIcon } from './icons';

export type TextFieldProps = Omit<ComponentProps<typeof Input>, 'name'> & {
	name?: string;
	label: JSX.Element;
	description?: JSX.Element;
	/** Shown when the browser's validation fails, or always while `invalid` is set. */
	error?: JSX.Element;
	invalid?: boolean;
	icon?: () => JSX.Element;
	clearable?: boolean;
};

/**
 * A labelled text input with an optional icon, clear button, hint and error.
 * @param props The label, hint, error and input attributes.
 * @returns The field.
 */
export function TextField(props: TextFieldProps) {
	const rest = omit(
		props,
		'label',
		'description',
		'error',
		'invalid',
		'icon',
		'clearable',
		'name',
	);

	return (
		<Field name={props.name} invalid={props.invalid}>
			<FieldLabel>{props.label}</FieldLabel>
			<InputGroup>
				<Show when={props.icon}>{(icon) => icon()()}</Show>
				<Input {...rest} />
				<Show when={props.clearable}>
					<InputClear aria-label='Clear'>
						<XIcon />
					</InputClear>
				</Show>
			</InputGroup>
			<Show when={props.description}>
				<FieldDescription>{props.description}</FieldDescription>
			</Show>
			<Show when={props.error}>
				<FieldError>{props.error}</FieldError>
			</Show>
		</Field>
	);
}
