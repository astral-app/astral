import { Match, Switch } from 'solid-js';

import { propTypes } from './phoenix-props';

type Props = {
	name: string;
	value: unknown;
	onChange: (value: unknown) => void;
	onRemove: () => void;
};

function parsedJson(text: string): unknown {
	try {
		return JSON.parse(text);
	} catch {
		return undefined;
	}
}

/**
 * One editable Phoenix property, with a control that fits its type.
 * @param props The property, its value and change handlers.
 * @returns The table row.
 */
export function PropField(props: Props) {
	const kind = () => {
		if (typeof props.value === 'boolean') return 'boolean';
		if (typeof props.value === 'number') return 'number';
		if (typeof props.value === 'string') return 'string';
		return 'table';
	};

	return (
		<tr>
			<th title={propTypes(props.name).join(' | ') || 'any'}>{props.name}</th>
			<td>
				<Switch>
					<Match when={kind() === 'boolean'}>
						<input
							type='checkbox'
							aria-label={props.name}
							checked={props.value === true}
							onChange={(event) => props.onChange(event.currentTarget.checked)}
						/>
					</Match>
					<Match when={kind() === 'number'}>
						<input
							class='pg-input'
							type='number'
							aria-label={props.name}
							value={String(props.value)}
							onInput={(event) => {
								const number = Number(event.currentTarget.value);

								if (Number.isFinite(number)) props.onChange(number);
							}}
						/>
					</Match>
					<Match when={kind() === 'string'}>
						<input
							class='pg-input'
							type='text'
							aria-label={props.name}
							value={String(props.value)}
							onInput={(event) => props.onChange(event.currentTarget.value)}
						/>
					</Match>
					<Match when={kind() === 'table'}>
						<input
							class='pg-input'
							type='text'
							aria-label={props.name}
							value={JSON.stringify(props.value)}
							onChange={(event) => {
								const parsed = parsedJson(event.currentTarget.value);

								if (parsed !== undefined) props.onChange(parsed);
							}}
						/>
					</Match>
				</Switch>
			</td>
			<td>
				<button
					type='button'
					class='gallery-remove'
					aria-label={`Remove ${props.name}`}
					onClick={() => props.onRemove()}
				>
					×
				</button>
			</td>
		</tr>
	);
}
