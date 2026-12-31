import { For, Repeat, Show, createMemo } from 'solid-js';

import { engine } from '~/studio/engine/engine';
import type { Blend, Kind, Layer } from '~/studio/engine/rust/studio-shader-layers.gen';
import { Button } from '~/ui';

import { edit } from './editable';
import { Field, Range, RemoveButton, Section } from './parts';
import { MOST_COLORS, type Shader } from './shader';

type LayersProps = { shader: Shader };
type LayerRowProps = {
	layer: Layer;
	index: number;
	count: number;
	kind: Kind | undefined;
	change: (layer: Layer) => void;
	move: (to: number) => void;
	remove: () => void;
};

const STEP = 0.01;
const BLENDS: [Blend, string][] = [
	['over', 'Normal'],
	['add', 'Glow'],
	['screen', 'Screen'],
	['multiply', 'Darken'],
];
const COLOR_LABELS = ['First colour', 'Second colour'];

function newLayer(kind: Kind): Layer {
	return {
		kind: kind.kind,
		values: kind.sliders.map((slider) => slider.start),
		colors: [0, 1],
		strength: 1,
		blend: kind.blend,
		code: '',
	};
}

function LayerRow(props: LayerRowProps) {
	const name = () => props.kind?.label ?? 'Own code';
	const position = () => `${name()}, layer ${props.count - props.index}`;

	return (
		<fieldset class='shader-layer'>
			<legend>{name()}</legend>
			<div class='shader-layer-tools'>
				<Button
					variant='secondary'
					size='sm'
					aria-label={`Bring ${position()} forward`}
					disabled={props.index === props.count - 1}
					onClick={() => props.move(props.index + 1)}
				>
					Forward
				</Button>
				<Button
					variant='secondary'
					size='sm'
					aria-label={`Send ${position()} back`}
					disabled={props.index === 0}
					onClick={() => props.move(props.index - 1)}
				>
					Back
				</Button>
				<RemoveButton label={`Remove ${position()}`} onClick={() => props.remove()} />
			</div>
			<Field label='Blend'>
				<select
					class='pg-input'
					onChange={(event) =>
						props.change({ ...props.layer, blend: event.currentTarget.value as Blend })
					}
				>
					<For each={BLENDS}>
						{([blend, label]) => (
							<option value={blend} selected={blend === props.layer.blend}>
								{label}
							</option>
						)}
					</For>
				</select>
			</Field>
			<Show
				when={props.kind}
				fallback={<p class='builder-help'>Written by hand. Change it in the code below.</p>}
			>
				{(kind) => (
					<>
						<For each={COLOR_LABELS}>
							{(label, side) => (
								<Field label={label}>
									<select
										class='pg-input'
										onChange={(event) =>
											props.change({
												...props.layer,
												colors: props.layer.colors.with(
													side(),
													Number(event.currentTarget.value),
												) as Layer['colors'],
											})
										}
									>
										<Repeat count={MOST_COLORS}>
											{(color) => (
												<option
													value={String(color)}
													selected={color === props.layer.colors[side()]}
												>
													Colour {color + 1}
												</option>
											)}
										</Repeat>
									</select>
								</Field>
							)}
						</For>
						<For each={kind().sliders}>
							{(slider, index) => (
								<Field label={slider.label}>
									<Range
										label={slider.label}
										min={slider.min}
										max={slider.max}
										step={STEP}
										reset={slider.start}
										value={props.layer.values[index()] ?? slider.start}
										onChange={(value) =>
											props.change({
												...props.layer,
												values: props.layer.values.with(index(), value),
											})
										}
									/>
								</Field>
							)}
						</For>
					</>
				)}
			</Show>
			<Field label='Strength'>
				<Range
					label='Strength'
					step={STEP}
					reset={1}
					value={props.layer.strength}
					onChange={(strength) => props.change({ ...props.layer, strength })}
				/>
			</Field>
		</fieldset>
	);
}

/**
 * Stacks waves, mist, stars and other shapes into a background and writes the shader's code from them.
 * @param props The shader, a store made by `editable`.
 * @returns The section, the front layer first.
 */
export function ShaderLayers(props: LayersProps) {
	const choices = engine.tool('shader_layers', null);
	const layers = createMemo(() => engine.tool('shader_layers_read', props.shader.code));
	const isFull = () => layers().length >= choices.most;
	const frontFirst = (row: number) => layers().length - 1 - row;

	function write(next: Layer[]) {
		const code = engine.tool('shader_layers_write', next);

		edit(props.shader, (shader) => (shader.code = code));
	}

	function move(from: number, to: number) {
		const next = layers().slice();

		next.splice(to, 0, ...next.splice(from, 1));
		write(next);
	}

	function add(name: string) {
		const kind = choices.kinds.find((known) => known.kind === name);

		if (kind && !isFull()) {
			write([...layers(), newLayer(kind)]);
		}
	}

	return (
		<Section
			title='Layers'
			help='Stack shapes like in a picture editor; the first one here is in front. They write the code below. Code you write yourself is one layer of its own.'
			meta={`${layers().length} of ${choices.most}`}
			wide
		>
			<select
				class='pg-input shader-layer-add'
				aria-label='Add a layer'
				disabled={isFull()}
				onChange={(event) => {
					add(event.currentTarget.value);
					event.currentTarget.value = '';
				}}
			>
				<option value=''>Add a layer…</option>
				<For each={choices.kinds}>
					{(kind) => <option value={kind.kind}>{kind.label}</option>}
				</For>
			</select>
			<div class='shader-layers'>
				<Repeat count={layers().length}>
					{(row) => (
						<Show when={layers()[frontFirst(row)]}>
							{(layer) => (
								<LayerRow
									layer={layer()}
									index={frontFirst(row)}
									count={layers().length}
									kind={choices.kinds.find((kind) => kind.kind === layer().kind)}
									change={(changed) =>
										write(layers().with(frontFirst(row), changed))
									}
									move={(to) => move(frontFirst(row), to)}
									remove={() => write(layers().toSpliced(frontFirst(row), 1))}
								/>
							)}
						</Show>
					)}
				</Repeat>
			</div>
		</Section>
	);
}
