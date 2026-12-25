import './builders.css';

import { For, Repeat, Show } from 'solid-js';

import { argbHex, parseArgb, tokenNamed, type Palette } from '~/studio/colors';
import { SURFACES, type Theme } from '~/studio/theme';
import { Button, Switch } from '~/ui';

import { ColorInput, Details, Field, Range, RemoveButton, Section, Swatch } from './parts';
import { edit } from './editable';
import { ElementRules } from './element-rules';

export type ThemeBuilderProps = { theme: Theme; palette: Palette };

type BuilderProps = ThemeBuilderProps;

const QUICK_TOKENS = [
	'BRAND_500',
	'TEXT_DEFAULT',
	'TEXT_STRONG',
	'TEXT_MUTED',
	'TEXT_LINK',
	'BACKGROUND_BASE_LOWER',
	'BACKGROUND_BASE_LOW',
	'BACKGROUND_SURFACE_HIGH',
	'STATUS_POSITIVE',
	'STATUS_DANGER',
	'MENTION_BACKGROUND',
];

/** Colour mappings: Discord token to replacement, with alpha, and quick chips for common tokens. */
function Colours(props: BuilderProps) {
	function tokenName(argb: string): string | undefined {
		const upper = argb.toUpperCase();

		for (const name of QUICK_TOKENS) {
			if (tokenNamed(props.palette, name) === upper) {
				return name;
			}
		}

		return (
			Object.entries(props.palette.tokens).find(([, value]) => value === upper)?.[0] ??
			Object.entries(props.palette.raw).find(([, value]) => value === upper)?.[0]
		);
	}

	function resolveToken(text: string): string | undefined {
		const trimmed = text.trim();

		return (
			tokenNamed(props.palette, trimmed) ??
			(parseArgb(trimmed) ? trimmed.toUpperCase() : undefined)
		);
	}

	function setFrom(index: number, text: string) {
		const resolved = resolveToken(text);

		if (resolved) {
			edit(props.theme, (theme) => (theme.colors[index].from = resolved));
		}
	}

	function originalColour(index: number): string {
		return props.theme.colors[index].from;
	}

	function setAlpha(index: number, alpha: number) {
		const color = parseArgb(props.theme.colors[index].to);

		if (color) {
			edit(
				props.theme,
				(theme) => (theme.colors[index].to = argbHex({ ...color, a: alpha * 255 })),
			);
		}
	}

	function addQuick(name: string) {
		const from = tokenNamed(props.palette, name);

		if (from && !props.theme.colors.some((entry) => entry.from === from)) {
			edit(props.theme, (theme) => theme.colors.push({ from, to: from }));
		}
	}

	function addColour() {
		const from = tokenNamed(props.palette, 'BRAND_500') ?? 'FF5865F2';

		edit(props.theme, (theme) => theme.colors.push({ from, to: 'FFF97316' }));
	}

	return (
		<Section title='Colours' help="Swap a Discord colour everywhere it's used." wide>
			<div class='builder-rows'>
				<Repeat count={props.theme.colors.length}>
					{(index) => (
						<div
							class='builder-color-row'
							data-from={props.theme.colors[index].from.toUpperCase()}
						>
							<Swatch argb={props.theme.colors[index].from} />
							<input
								class='builder-input'
								list='theme-token-list'
								placeholder='Token or AARRGGBB'
								aria-label='Discord colour'
								value={
									tokenName(props.theme.colors[index].from) ??
									props.theme.colors[index].from
								}
								onChange={(event) => setFrom(index, event.currentTarget.value)}
							/>
							<span class='builder-arrow'>→</span>
							<ColorInput
								value={props.theme.colors[index].to}
								keepAlpha
								label='New colour'
								reset={originalColour(index)}
								onChange={(value) =>
									edit(props.theme, (theme) => (theme.colors[index].to = value))
								}
							/>
							<Range
								label='Opacity'
								reset={1}
								value={(parseArgb(props.theme.colors[index].to)?.a ?? 255) / 255}
								onChange={(alpha) => setAlpha(index, alpha)}
							/>
							<RemoveButton
								label='Remove colour'
								onClick={() =>
									edit(props.theme, (theme) => theme.colors.splice(index, 1))
								}
							/>
						</div>
					)}
				</Repeat>
			</div>
			<Button class='builder-add' variant='secondary' size='sm' onClick={addColour}>
				Add colour
			</Button>
			<div class='builder-chips'>
				<For each={QUICK_TOKENS}>
					{(name) => (
						<button class='builder-chip' type='button' onClick={() => addQuick(name)}>
							<Swatch argb={tokenNamed(props.palette, name)} />
							{name.toLowerCase().replace(/_/g, ' ')}
						</button>
					)}
				</For>
			</div>
		</Section>
	);
}

/** Gradient stops and a background image or animation. */
function Background(props: BuilderProps) {
	return (
		<Section title='Background'>
			<div class='builder-rows'>
				<Repeat count={props.theme.gradient.length}>
					{(index) => (
						<div class='builder-color-row'>
							<ColorInput
								value={props.theme.gradient[index]}
								label={`Stop ${index + 1}`}
								onChange={(value) =>
									edit(props.theme, (theme) => (theme.gradient[index] = value))
								}
							/>
							<span class='builder-label'>Stop {index + 1}</span>
							<RemoveButton
								label={`Remove stop ${index + 1}`}
								onClick={() =>
									edit(props.theme, (theme) => theme.gradient.splice(index, 1))
								}
							/>
						</div>
					)}
				</Repeat>
			</div>
			<Button
				class='builder-add'
				variant='secondary'
				size='sm'
				onClick={() =>
					edit(props.theme, (theme) =>
						theme.gradient.push(theme.gradient.at(-1) ?? '#1A0C08'),
					)
				}
			>
				Add stop
			</Button>
			<Field
				label='Image URL'
				changed={Boolean(props.theme.image)}
				reset={() => edit(props.theme, (theme) => (theme.image = ''))}
			>
				<input
					class='builder-input'
					placeholder='https://…'
					value={props.theme.image}
					onChange={(event) =>
						edit(
							props.theme,
							(theme) => (theme.image = event.currentTarget.value.trim()),
						)
					}
				/>
			</Field>
			<Field
				label='Animation URL'
				changed={Boolean(props.theme.animation)}
				reset={() => edit(props.theme, (theme) => (theme.animation = ''))}
			>
				<input
					class='builder-input'
					placeholder='A Lottie file, https://….json'
					value={props.theme.animation}
					onChange={(event) =>
						edit(
							props.theme,
							(theme) => (theme.animation = event.currentTarget.value.trim()),
						)
					}
				/>
			</Field>
			<Field label='Image opacity'>
				<Range
					label='Image opacity'
					reset={1}
					value={props.theme.opacity}
					onChange={(value) => edit(props.theme, (theme) => (theme.opacity = value))}
				/>
			</Field>
		</Section>
	);
}

/** One tint over Discord's greys, with optional own tints per surface group. */
function Tint(props: BuilderProps) {
	return (
		<Section title='Tint'>
			<Switch
				label="Tint Discord's greys"
				checked={Boolean(props.theme.tint.color)}
				onCheckedChange={(on) =>
					edit(props.theme, (theme) => (theme.tint.color = on ? '#F97316' : ''))
				}
			/>
			<Show when={props.theme.tint.color}>
				<Field label='Colour'>
					<ColorInput
						value={props.theme.tint.color}
						label='Tint colour'
						reset='#F97316'
						onChange={(value) =>
							edit(props.theme, (theme) => (theme.tint.color = value))
						}
					/>
				</Field>
				<Field label='Saturation'>
					<Range
						label='Saturation'
						reset={0.4}
						value={props.theme.tint.saturation}
						onChange={(value) =>
							edit(props.theme, (theme) => (theme.tint.saturation = value))
						}
					/>
				</Field>
				<Field label='Neutral'>
					<Range
						label='Neutral'
						reset={0.3}
						value={props.theme.tint.neutral}
						onChange={(value) =>
							edit(props.theme, (theme) => (theme.tint.neutral = value))
						}
					/>
				</Field>
				<For each={SURFACES}>
					{(name) => (
						<div class='builder-surface'>
							<Switch
								label={`Own tint for ${name}`}
								checked={Boolean(props.theme.surfaces[name].color)}
								onCheckedChange={(on) =>
									edit(
										props.theme,
										(theme) =>
											(theme.surfaces[name] = {
												color: on ? '#FFEDD5' : '',
												saturation: 0.4,
											}),
									)
								}
							/>
							<Show when={props.theme.surfaces[name].color}>
								<div class='builder-color-row'>
									<ColorInput
										value={props.theme.surfaces[name].color}
										label={`${name} tint`}
										reset='#FFEDD5'
										onChange={(value) =>
											edit(
												props.theme,
												(theme) => (theme.surfaces[name].color = value),
											)
										}
									/>
									<Range
										label={`${name} saturation`}
										reset={0.4}
										value={props.theme.surfaces[name].saturation}
										onChange={(value) =>
											edit(
												props.theme,
												(theme) =>
													(theme.surfaces[name].saturation = value),
											)
										}
									/>
								</div>
							</Show>
						</div>
					)}
				</For>
			</Show>
		</Section>
	);
}

/**
 * The theme form: details, colour mappings, background, tint and scale.
 * @param props The theme, a store made by `editable`, and Discord's palette.
 * @returns The builder.
 */
export function ThemeBuilder(props: ThemeBuilderProps) {
	function tokenNames(): string[] {
		return [
			...new Set([...Object.keys(props.palette.tokens), ...Object.keys(props.palette.raw)]),
		];
	}

	return (
		<>
			<datalist id='theme-token-list'>
				<For each={tokenNames()}>{(name) => <option value={name} />}</For>
			</datalist>
			<Details addon={props.theme} />
			<Colours theme={props.theme} palette={props.palette} />
			<ElementRules theme={props.theme} />
			<Background theme={props.theme} palette={props.palette} />
			<Tint theme={props.theme} palette={props.palette} />
			<Section title='Scale'>
				<Field label='Corner radius'>
					<Range
						label='Corner radius'
						reset={1}
						value={props.theme.radius}
						min={0}
						max={2}
						onChange={(value) => edit(props.theme, (theme) => (theme.radius = value))}
					/>
				</Field>
				<Field label='Font size'>
					<Range
						label='Font size'
						reset={1}
						value={props.theme.font}
						min={0.8}
						max={1.4}
						onChange={(value) => edit(props.theme, (theme) => (theme.font = value))}
					/>
				</Field>
			</Section>
		</>
	);
}
