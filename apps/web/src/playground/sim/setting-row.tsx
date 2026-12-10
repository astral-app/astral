import { For, Match, Show, Switch, createSignal } from 'solid-js';

import { list, type Context, type SettingRow as Row } from './report';

export type SettingRowProps = { row: Row; ctx: Context };

type ToggleProps = { on: boolean; change: (next: boolean) => void; label?: string };

const HEX = /^#[0-9a-f]{6}$/i;
const FALLBACK_COLOR = '#5865f2';

// UNKNOWN: a setting's value is whatever the plugin stored; only scalars print.
function plain(value: unknown): string {
	return typeof value === 'string' || typeof value === 'number' || typeof value === 'boolean'
		? String(value)
		: '';
}

function Toggle(props: ToggleProps) {
	return (
		<button
			class={['switch', { on: props.on }]}
			type='button'
			role='switch'
			aria-checked={props.on ? 'true' : 'false'}
			aria-label={props.label ?? 'Toggle'}
			onClick={(event) => {
				event.stopPropagation();
				props.change(!props.on);
			}}
		>
			<span class='knob' />
		</button>
	);
}

/**
 * One row of a plugin's settings, drawn by its kind: switch, choice, number, text, colour, button or notice.
 * @param props The row and the context its changes push to.
 * @returns The row.
 */
export function SettingRow(props: SettingRowProps) {
	const text = () => (typeof props.row.value === 'string' ? props.row.value : '');
	const number = () => (typeof props.row.value === 'number' ? props.row.value : 0);
	const [shown, setShown] = createSignal(() => number());
	const optionTitle = () =>
		list(props.row.options).find((option) => option.value === props.row.value)?.title ??
		plain(props.row.value);

	// UNKNOWN: a setting's value is whatever its kind holds: a boolean, string or number.
	function set(value: unknown) {
		props.ctx.push({ kind: 'setting', key: props.row.key, value });
	}

	return (
		<div
			class={['settings-row', `kind-${props.row.kind}`]}
			title={props.row.kind === 'choice' ? optionTitle() : undefined}
			role='presentation'
			onClick={() =>
				props.row.kind === 'button' &&
				props.ctx.push({ kind: 'setting_button', key: props.row.key })
			}
		>
			<Show when={props.row.kind === 'notice'}>
				<span class='notice-mark'>ⓘ</span>
			</Show>
			<div class='settings-row-text'>
				<div class='settings-row-title'>{props.row.title ?? props.row.key}</div>
				<Show when={props.row.subtitle}>
					<div class='settings-row-subtitle'>{props.row.subtitle}</div>
				</Show>
			</div>
			<Switch>
				<Match when={props.row.kind === 'switch'}>
					<Toggle on={props.row.value === true} change={set} label={props.row.title} />
				</Match>
				<Match when={props.row.kind === 'choice'}>
					<select
						class='row-select'
						value={text()}
						onChange={(event) => set(event.currentTarget.value)}
					>
						<For each={list(props.row.options)} keyed={(option) => option.value}>
							{(option) => (
								<option value={option().value}>
									{option().title ?? option().value}
								</option>
							)}
						</For>
					</select>
				</Match>
				<Match when={props.row.kind === 'number'}>
					<div class='row-number'>
						<input
							type='range'
							min={props.row.min ?? 0}
							max={props.row.max ?? 100}
							step={props.row.step ?? 1}
							value={number()}
							onInput={(event) => setShown(Number(event.currentTarget.value))}
							onChange={(event) => set(Number(event.currentTarget.value))}
						/>
						<span class='row-number-value'>{shown()}</span>
					</div>
				</Match>
				<Match when={props.row.kind === 'text'}>
					<input
						class='row-text'
						value={text()}
						onChange={(event) => set(event.currentTarget.value)}
					/>
				</Match>
				<Match when={props.row.kind === 'color'}>
					<input
						class='row-color'
						type='color'
						value={HEX.test(text()) ? text() : FALLBACK_COLOR}
						onChange={(event) => set(event.currentTarget.value)}
					/>
				</Match>
				<Match when={props.row.kind === 'button'}>
					<span class='row-chevron'>
						{props.row.detail ? `${props.row.detail} ›` : '›'}
					</span>
				</Match>
			</Switch>
		</div>
	);
}
