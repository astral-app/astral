import './builders.css';

import { Repeat, Show, createEffect, createSignal } from 'solid-js';

import type { Undoable } from '~/studio/edit-history';
import { CodeEditor } from '~/studio/editor/code-editor';
import { chatLiveliness, DEFAULT_LIVELINESS, setChatLiveliness } from '~/studio/sim/shader-chat';
import { shaderProblem } from '~/studio/sim/shader-problem';
import { Button, Switch } from '~/ui';

import { edit } from './editable';
import { FlashPanel } from './flash-panel';
import { ColorInput, Details, Field, Range, RemoveButton, Section } from './parts';
import { phoneShaderProblem } from './phone-shader';
import { ShaderLayers } from './shader-layers';
import { DEFAULT_OPACITY, FASTEST, MOST_COLORS, SLOWEST, shaderLine, type Shader } from './shader';

export type ShaderBuilderProps = { shader: Shader; steps: Pick<Undoable, 'undo' | 'redo'> };

const NEW_COLOR = '#A77BFF';
const NO_ENTRIES = new Map();

/**
 * The shader form: details, its code, then its colours, speed and strength.
 * @param props The shader, a store made by `editable`, and how to undo a change of it.
 * @returns The builder.
 */
export function ShaderBuilder(props: ShaderBuilderProps) {
	const [refusal, setRefusal] = createSignal('');
	const problem = () => refusal() || shaderProblem();
	const problems = () =>
		problem() ? [{ ...shaderLine(problem()), severity: 'error' as const }] : [];

	createEffect(
		() => props.shader.code,
		(code) => {
			let replaced = false;

			void phoneShaderProblem(code).then((found) => !replaced && setRefusal(found));

			return () => {
				replaced = true;
			};
		},
	);

	return (
		<>
			<Details addon={props.shader} />
			<ShaderLayers shader={props.shader} />
			<Section
				title='Code'
				help='WGSL. paint gives the colour of one point behind the chats: at runs from 0 to 1 across the screen, size is the screen in pixels, time counts seconds and theme_color(0) to theme_color(3) are the colours. chat_liveliness(), chat_quiet_seconds() and chat_typing() say how busy the open chat is.'
				wide
			>
				<div class='shader-code'>
					<CodeEditor
						value={props.shader.code}
						lua={false}
						path='shader.wgsl'
						entries={NO_ENTRIES}
						problems={problems()}
						onInput={(code) => edit(props.shader, (shader) => (shader.code = code))}
						onUndo={() => props.steps.undo()}
						onRedo={() => props.steps.redo()}
					/>
				</div>
				<Show when={problem()}>
					{(text) => (
						<p class='shader-problem' role='alert'>
							{text()}
						</p>
					)}
				</Show>
			</Section>
			<Section
				title='Colours'
				help="Up to four. Without any, the shader takes the theme's colours."
				meta={`${props.shader.colors.length} of ${MOST_COLORS}`}
			>
				<div class='builder-rows'>
					<Repeat count={props.shader.colors.length}>
						{(index) => (
							<div class='sound-row'>
								<ColorInput
									label={`Colour ${index + 1}`}
									value={`FF${props.shader.colors[index].slice(1)}`}
									onChange={(argb) =>
										edit(
											props.shader,
											(shader) =>
												(shader.colors[index] = `#${argb.slice(-6)}`),
										)
									}
								/>
								<RemoveButton
									label={`Remove colour ${index + 1}`}
									onClick={() =>
										edit(props.shader, (shader) =>
											shader.colors.splice(index, 1),
										)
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
					disabled={props.shader.colors.length >= MOST_COLORS}
					onClick={() =>
						edit(props.shader, (shader) => {
							shader.colors.push(NEW_COLOR);
						})
					}
				>
					Add colour
				</Button>
			</Section>
			<Section
				title='Flashing'
				help='More than three flashes a second over a quarter of the view can trigger a seizure. This draws the first minute and some later moments with the strongest contrasts and looks for them, by the published web limit for a phone held 30 cm away.'
			>
				<FlashPanel shader={props.shader} />
			</Section>
			<Section title='Motion' help='How fast it moves and how strongly it shows.'>
				<Field label='Speed'>
					<Range
						label='Speed'
						min={SLOWEST}
						max={FASTEST}
						reset={1}
						value={props.shader.speed}
						onChange={(speed) => edit(props.shader, (shader) => (shader.speed = speed))}
					/>
				</Field>
				<Field label='Strength'>
					<Range
						label='Strength'
						reset={DEFAULT_OPACITY}
						value={props.shader.opacity}
						onChange={(opacity) =>
							edit(props.shader, (shader) => (shader.opacity = opacity))
						}
					/>
				</Field>
				<Switch
					label='Wait for messages'
					description='It stands still until a message arrives, then moves for three seconds. This saves battery.'
					checked={Boolean(props.shader.wakesOnMessages)}
					onCheckedChange={(on) =>
						edit(props.shader, (shader) => (shader.wakesOnMessages = on))
					}
				/>
			</Section>
			<Section
				title='Try it'
				help='How busy the chat behind it seems here. This is not saved.'
			>
				<Field label='Chat'>
					<Range
						label='Chat'
						reset={DEFAULT_LIVELINESS}
						value={chatLiveliness()}
						onChange={setChatLiveliness}
					/>
				</Field>
			</Section>
		</>
	);
}
