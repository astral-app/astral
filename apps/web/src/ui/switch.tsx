import { Switch as SwitchPart, SwitchThumb } from '@ui-sdk/solid/switch';
import { Show, omit, type ComponentProps } from 'solid-js';
import type { JSX } from '@solidjs/web';

export type SwitchProps = Omit<ComponentProps<typeof SwitchPart>, 'children'> & {
	label: JSX.Element;
	description?: JSX.Element;
};

/**
 * A labelled on/off setting row.
 * @param props The label, description and switch attributes.
 * @returns The row.
 */
export function Switch(props: SwitchProps) {
	const rest = omit(props, 'label', 'description');

	return (
		<label data-name='switch-row'>
			<span data-name='switch-text'>
				<span data-name='switch-label'>{props.label}</span>
				<Show when={props.description}>
					<span data-name='switch-description'>{props.description}</span>
				</Show>
			</span>
			<SwitchPart {...rest}>
				<SwitchThumb />
			</SwitchPart>
		</label>
	);
}
