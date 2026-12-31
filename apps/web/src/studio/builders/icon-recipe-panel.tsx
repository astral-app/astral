import { For, Show } from 'solid-js';

import type { Recipe } from '~/studio/engine/rust/icon-recipe-recipe.gen';
import { Button, Switch } from '~/ui';

import { edit } from './editable';
import type { IconPack } from './icon-pack';
import { STARTING_RECIPES } from './icon-recipe';
import { ColorInput, Field, Range, Section } from './parts';

export type IconRecipePanelProps = { pack: IconPack };

type ControlsProps = { recipe: Recipe; onChange: (change: (recipe: Recipe) => void) => void };

const SECOND_COLOR = '#EC4899';
const INSIDE_COLOR = '#8B5CF6';
const SHADOW = { color: '#80000000', x: 0, y: 1, blur: 1.5 };
const SQUARES = 20;

function Colors(props: ControlsProps) {
	return (
		<>
			<Field label='Color'>
				<ColorInput
					label='Color'
					value={props.recipe.fill.from}
					onChange={(color) => props.onChange((recipe) => (recipe.fill.from = color))}
				/>
			</Field>
			<Switch
				label='Two colors'
				checked={Boolean(props.recipe.fill.to)}
				onCheckedChange={(on) =>
					props.onChange((recipe) => (recipe.fill.to = on ? SECOND_COLOR : null))
				}
			/>
			<Show when={props.recipe.fill.to}>
				{(color) => (
					<Field label='Second color'>
						<ColorInput
							label='Second color'
							value={color()}
							onChange={(next) => props.onChange((recipe) => (recipe.fill.to = next))}
						/>
					</Field>
				)}
			</Show>
			<Show when={props.recipe.fill.to}>
				<Field label='Direction'>
					<Range
						label='Direction'
						max={360}
						step={15}
						value={props.recipe.fill.angle ?? 0}
						onChange={(angle) =>
							props.onChange((recipe) => (recipe.fill.angle = angle))
						}
					/>
				</Field>
			</Show>
			<Switch
				label='Fill the inside'
				checked={Boolean(props.recipe.inside)}
				onCheckedChange={(on) =>
					props.onChange(
						(recipe) => (recipe.inside = on ? { color: INSIDE_COLOR } : null),
					)
				}
			/>
			<Show when={props.recipe.inside}>
				{(inside) => (
					<Field label='Inside color'>
						<ColorInput
							label='Inside color'
							value={inside().color}
							onChange={(color) =>
								props.onChange((recipe) => (recipe.inside = { color }))
							}
						/>
					</Field>
				)}
			</Show>
		</>
	);
}

function Shapes(props: ControlsProps) {
	return (
		<>
			<Field label='Thicker lines'>
				<Range
					label='Thicker lines'
					max={1}
					step={0.1}
					value={props.recipe.thicker ?? 0}
					onChange={(thicker) =>
						props.onChange((recipe) => (recipe.thicker = thicker || null))
					}
				/>
			</Field>
			<Switch
				label='Pixels'
				checked={Boolean(props.recipe.pixels)}
				onCheckedChange={(on) =>
					props.onChange((recipe) => (recipe.pixels = on ? SQUARES : null))
				}
			/>
			<Show when={props.recipe.pixels}>
				{(pixels) => (
					<Field label='Squares'>
						<Range
							label='Squares'
							min={8}
							max={48}
							step={1}
							value={pixels()}
							onChange={(next) => props.onChange((recipe) => (recipe.pixels = next))}
						/>
					</Field>
				)}
			</Show>
			<Switch
				label='Shadow'
				checked={Boolean(props.recipe.shadow)}
				onCheckedChange={(on) =>
					props.onChange((recipe) => (recipe.shadow = on ? { ...SHADOW } : null))
				}
			/>
			<Show when={props.recipe.shadow}>
				{(shadow) => (
					<>
						<Field label='Shadow color'>
							<ColorInput
								keepAlpha
								label='Shadow color'
								value={shadow().color}
								onChange={(color) =>
									props.onChange(
										(recipe) => (recipe.shadow = { ...shadow(), color }),
									)
								}
							/>
						</Field>
						<Field label='Shadow blur'>
							<Range
								label='Shadow blur'
								max={4}
								step={0.1}
								value={shadow().blur ?? 0}
								onChange={(blur) =>
									props.onChange(
										(recipe) => (recipe.shadow = { ...shadow(), blur }),
									)
								}
							/>
						</Field>
					</>
				)}
			</Show>
		</>
	);
}

/**
 * The recipe that redraws every one-colour icon the pack has no picture for.
 * @param props The icon pack, a store made by `editable`.
 * @returns The section.
 */
export function IconRecipePanel(props: IconRecipePanelProps) {
	function use(recipe: Recipe | null) {
		edit(props.pack, (pack) => (pack.recipe = recipe && structuredClone(recipe)));
	}

	function change(apply: (recipe: Recipe) => void) {
		edit(props.pack, (pack) => {
			if (pack.recipe) {
				apply(pack.recipe);
			}
		});
	}

	return (
		<Section
			title='Recipe'
			help="Restyles every icon you don't replace below. Icons in color stay as they are."
			wide
		>
			<div class='recipe-starts'>
				<For each={STARTING_RECIPES}>
					{(start) => (
						<Button variant='secondary' size='sm' onClick={() => use(start.recipe)}>
							{start.label}
						</Button>
					)}
				</For>
				<Show when={props.pack.recipe}>
					<Button variant='secondary' size='sm' onClick={() => use(null)}>
						No recipe
					</Button>
				</Show>
			</div>
			<Show when={props.pack.recipe}>
				{(recipe) => (
					<>
						<Colors recipe={recipe()} onChange={change} />
						<Shapes recipe={recipe()} onChange={change} />
					</>
				)}
			</Show>
		</Section>
	);
}
