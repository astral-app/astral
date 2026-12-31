import { createEffect, createSignal } from 'solid-js';

import { phoneShaderProblem } from '~/studio/builders/phone-shader';
import type { PhoenixNode } from '~/studio/engine/preview';

import { requestFrame } from './phone-window';
import { chatLiveliness, chatNumbers, messageGap, WAVE_MS, wavePace } from './shader-chat';
import { shaderInputs } from './shader-node';
import { setShaderProblem, shaderMoment } from './shader-problem';

export type ShaderViewProps = {
	node: PhoenixNode;
	resting?: boolean;
	backdrop?: string;
	opacity?: number;
	style?: string;
};

type Scene = { draw: (seconds: number, chat: number[]) => void; close: () => void };

const FRAME_MS = 1000 / 30;
const LONGEST_STEP_MS = 100;
const SPEED = 2;
const CHAT = 20;
const WAKES = 23;

let shared: Promise<GPUDevice | undefined> | undefined;

async function openDevice(): Promise<GPUDevice | undefined> {
	const adapter = await navigator.gpu?.requestAdapter();
	const device = await adapter?.requestDevice();

	void device?.lost.then(() => {
		shared = undefined;
	});

	return device;
}

async function openScene(
	canvas: HTMLCanvasElement,
	source: string,
	inputs: number[],
): Promise<Scene | string | undefined> {
	const refusal = await phoneShaderProblem(source);

	if (refusal) {
		return refusal;
	}

	shared ??= openDevice();

	const device = await shared;
	const context = canvas.getContext('webgpu');

	if (!device || !context) {
		return undefined;
	}

	device.pushErrorScope('validation');

	const module = device.createShaderModule({ code: source });
	const format = navigator.gpu.getPreferredCanvasFormat();
	const pipeline = await device
		.createRenderPipelineAsync({
			layout: 'auto',
			vertex: { module, entryPoint: 'vs_main' },
			fragment: { module, entryPoint: 'fs_main', targets: [{ format }] },
		})
		.catch(() => undefined);
	const refused = await device.popErrorScope();
	const wrong = (await module.getCompilationInfo()).messages.find(({ type }) => type === 'error');

	if (!pipeline || refused || wrong) {
		return wrong
			? `line ${wrong.lineNum}: ${wrong.message}`
			: (refused?.message ?? 'the shader does not compile');
	}

	context.configure({ device, format, alphaMode: 'premultiplied' });

	const numbers = new Float32Array(inputs);
	const buffer = device.createBuffer({
		size: numbers.byteLength,
		usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
	});
	const group = device.createBindGroup({
		layout: pipeline.getBindGroupLayout(0),
		entries: [{ binding: 0, resource: { buffer } }],
	});

	function draw(seconds: number, chat: number[]) {
		const ratio = Math.min(window.devicePixelRatio || 1, 2);
		const width = Math.max(1, Math.round(canvas.clientWidth * ratio));
		const height = Math.max(1, Math.round(canvas.clientHeight * ratio));

		if (canvas.width !== width || canvas.height !== height) {
			canvas.width = width;
			canvas.height = height;
		}

		numbers[0] = seconds;

		if (numbers.length > WAKES) {
			numbers.set(chat, CHAT);
		}

		device!.queue.writeBuffer(buffer, 0, numbers);

		const encoder = device!.createCommandEncoder();
		const pass = encoder.beginRenderPass({
			colorAttachments: [
				{
					view: context!.getCurrentTexture().createView(),
					loadOp: 'clear',
					storeOp: 'store',
				},
			],
		});

		pass.setPipeline(pipeline!);
		pass.setBindGroup(0, group);
		pass.draw(3);
		pass.end();
		device!.queue.submit([encoder.finish()]);
	}

	return { draw, close: () => buffer.destroy() };
}

/**
 * Draws a shader with the browser's WebGPU, on its own clock.
 * @param props The shader node, whether it stands still, what lies behind it and its CSS.
 * @returns The shader's picture.
 */
export function ShaderView(props: ShaderViewProps) {
	const [canvas, setCanvas] = createSignal<HTMLCanvasElement>();
	const source = () => String(props.node.props.shaderSource ?? '');
	const inputs = () => shaderInputs(props.node).join(',');
	let seconds = 0;
	let heard = performance.now();

	createEffect(shaderMoment, (moment) => {
		if (moment) {
			seconds = moment.seconds * (shaderInputs(props.node)[SPEED] || 1);
		}
	});

	createEffect(
		() => [canvas(), source(), inputs(), props.resting === true] as const,
		([element, code, numbers, resting]) => {
			if (!element || !code || !numbers) {
				return undefined;
			}

			const read = numbers.split(',').map(Number);
			const wakes = read[WAKES] === 1;
			let scene: Scene | undefined;
			let closed = false;
			let last = 0;

			function step(now: number) {
				if (closed || !scene) {
					return;
				}

				const liveliness = chatLiveliness();

				if (now - heard >= messageGap(liveliness)) {
					heard = now;
				}

				const quiet = Math.max(0, now - heard);
				const stands = wakes && last - heard >= WAVE_MS;

				if (!stands && now - last >= FRAME_MS - 1) {
					const pace = wakes ? wavePace(quiet) : 1;
					const passed = Math.min(now - last, LONGEST_STEP_MS) / 1000;

					seconds += passed * (read[SPEED] || 1) * pace;
					last = now;
					scene.draw(seconds, chatNumbers(liveliness, quiet));
				}

				if (!resting) {
					requestFrame(step);
				}
			}

			void openScene(element, code, read)
				.then((opened) => {
					if (typeof opened === 'string') {
						if (!closed) {
							setShaderProblem(opened);
						}

						return;
					}

					if (closed) {
						opened?.close();

						return;
					}

					setShaderProblem('');
					scene = opened;
					requestFrame(step);
				})
				.catch((error: Error) => console.error('Failed to draw the shader:', error));

			return () => {
				closed = true;
				scene?.close();
				setShaderProblem('');
			};
		},
	);

	return (
		<div
			class='phoenix-shader'
			style={`${props.style ?? ''};background:${props.backdrop ?? 'transparent'}`}
		>
			<canvas ref={setCanvas} style={`opacity:${props.opacity ?? 1}`} />
		</div>
	);
}
