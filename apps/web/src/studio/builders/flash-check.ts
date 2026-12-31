import type { Flashing } from '~/studio/engine/rust/graphics-flashing.gen';

import type { ZipFile } from '~/studio/export';
import { parseToml } from '~/studio/engine/tools';
import { shaderFlashes, shaderInputs, wholeShader } from '~/studio/engine/preview';
import { toBase64 } from '~/studio/workspace/base64';

import { FASTEST, SHADER_FILE, SLOWEST, shaderCode, shaderFileIn } from './shader';

const WIDTH = 32;
const HEIGHT = 70;
const FRAMES_A_SECOND = 30;
/** How long the start of a shader is checked for, in seconds. */
export const CHECKED_S = 60;
const LATER_S = 4;
const LATEST_S = 3600;
const LATER_PARTS = 8;
const AT_ONCE = 64;
const INPUT_STRIDE = 256;
const PIXEL_BYTES = 4;
const SPEED_STEPS = 6;
const WHITE = 0xff_ff_ff_ff;
const BLACK = 0xff_00_00_00;
const RED = 0xff_ff_00_00;
const READS_CHAT = /\bchat_(?:liveliness|quiet_seconds|typing)\b/;
const CONTRASTS = [
	[WHITE, BLACK, WHITE, BLACK],
	[RED, BLACK, RED, WHITE],
];

type Part = { begins: number; seconds: number };
type Look = { colors: number[]; speed: number; busy: boolean };
type Film = (part: Part, look: Look) => Promise<Uint8Array>;

function parts(): Part[] {
	const later = Array.from({ length: LATER_PARTS }, () => ({
		begins: Math.round(CHECKED_S + Math.random() * (LATEST_S - CHECKED_S)),
		seconds: LATER_S,
	}));

	return [{ begins: 0, seconds: CHECKED_S }, ...later];
}

async function openFilm(code: string): Promise<Film | undefined> {
	const adapter = await navigator.gpu?.requestAdapter();
	const device = await adapter?.requestDevice();

	if (!device) {
		return undefined;
	}

	const whole = await wholeShader(code);

	device.pushErrorScope('validation');

	const module = device.createShaderModule({ code: whole });
	const format = 'rgba8unorm';
	const pipeline = await device
		.createRenderPipelineAsync({
			layout: 'auto',
			vertex: { module, entryPoint: 'vs_main' },
			fragment: { module, entryPoint: 'fs_main', targets: [{ format }] },
		})
		.catch(() => undefined);

	if ((await device.popErrorScope()) || !pipeline) {
		device.destroy();
		throw new Error('The shader does not compile.');
	}

	const sheet = device.createTexture({
		size: [WIDTH * AT_ONCE, HEIGHT],
		format,
		usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC,
	});
	const inputs = device.createBuffer({
		size: INPUT_STRIDE * AT_ONCE,
		usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
	});
	const rowBytes = WIDTH * AT_ONCE * PIXEL_BYTES;
	const copied = device.createBuffer({
		size: rowBytes * HEIGHT,
		usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ,
	});
	const groups = Array.from({ length: AT_ONCE }, (_, frame) =>
		device.createBindGroup({
			layout: pipeline.getBindGroupLayout(0),
			entries: [
				{
					binding: 0,
					resource: {
						buffer: inputs,
						offset: frame * INPUT_STRIDE,
						size: INPUT_STRIDE,
					},
				},
			],
		}),
	);

	async function draw(
		begins_s: number,
		first: number,
		count: number,
		look: Look,
	): Promise<Uint8Array> {
		const numbers = new Float32Array((INPUT_STRIDE / 4) * AT_ONCE);

		for (const [frame, read] of (
			await shaderInputs({ begins_s, first, frames: count, ...look })
		).entries()) {
			numbers.set(read, (frame * INPUT_STRIDE) / 4);
		}

		device!.pushErrorScope('validation');
		device!.queue.writeBuffer(inputs, 0, numbers);

		const encoder = device!.createCommandEncoder();
		const pass = encoder.beginRenderPass({
			colorAttachments: [{ view: sheet.createView(), loadOp: 'clear', storeOp: 'store' }],
		});

		pass.setPipeline(pipeline!);

		for (let frame = 0; frame < count; frame += 1) {
			pass.setViewport(frame * WIDTH, 0, WIDTH, HEIGHT, 0, 1);
			pass.setScissorRect(frame * WIDTH, 0, WIDTH, HEIGHT);
			pass.setBindGroup(0, groups[frame]!);
			pass.draw(3);
		}

		pass.end();
		encoder.copyTextureToBuffer({ texture: sheet }, { buffer: copied, bytesPerRow: rowBytes }, [
			WIDTH * AT_ONCE,
			HEIGHT,
		]);
		device!.queue.submit([encoder.finish()]);

		const failure = await device!.popErrorScope();

		if (failure) {
			throw new Error(`The shader cannot be drawn to look for flashes: ${failure.message}`);
		}

		await copied.mapAsync(GPUMapMode.READ);

		const pixels = new Uint8Array(copied.getMappedRange());
		const frames = new Uint8Array(count * WIDTH * HEIGHT * 3);
		let at = 0;

		for (let frame = 0; frame < count; frame += 1) {
			for (let y = 0; y < HEIGHT; y += 1) {
				for (let x = 0; x < WIDTH; x += 1) {
					const from = y * rowBytes + (frame * WIDTH + x) * PIXEL_BYTES;

					frames[at] = pixels[from]!;
					frames[at + 1] = pixels[from + 1]!;
					frames[at + 2] = pixels[from + 2]!;
					at += 3;
				}
			}
		}

		copied.unmap();

		return frames;
	}

	return async ({ begins, seconds }, look) => {
		const frames = seconds * FRAMES_A_SECOND;
		const film = new Uint8Array(frames * WIDTH * HEIGHT * 3);

		for (let first = 0; first < frames; first += AT_ONCE) {
			const count = Math.min(AT_ONCE, frames - first);

			film.set(await draw(begins, first, count, look), first * WIDTH * HEIGHT * 3);
		}

		return film;
	};
}

function flashesIn(film: Uint8Array, begins: number): Promise<Flashing[]> {
	return shaderFlashes({
		frames: toBase64(film),
		width: WIDTH,
		height: HEIGHT,
		begins_s: begins,
	});
}

export type FlashReport = {
	flashes: Flashing[];
	/** The highest speed it stays within the limit at, or undefined when none does. */
	safeSpeed: number | undefined;
};

async function watchShader(code: string) {
	const film = await openFilm(code);

	if (!film) {
		return undefined;
	}

	const watched = parts();
	const chats = READS_CHAT.test(code) ? [false, true] : [false];
	const looks = CONTRASTS.flatMap((colors) => chats.map((busy) => ({ colors, busy })));

	return async (speed: number): Promise<Flashing[]> => {
		const found: Flashing[] = [];

		for (const part of watched) {
			for (const look of looks) {
				const drawn = await film(part, { ...look, speed });

				found.push(...(await flashesIn(drawn, part.begins)));
			}
		}

		return found.sort((left, right) => left.from_s - right.from_s);
	};
}

/**
 * Draws a shader small and finds where it flashes more than three times a second.
 * @param code The shader's paint function.
 * @param speed How fast the addon runs it.
 * @returns What flashes at that speed and the highest safe one, or undefined without WebGPU.
 */
export async function checkFlashes(code: string, speed: number): Promise<FlashReport | undefined> {
	const flashesAt = await watchShader(code);

	if (!flashesAt) {
		return undefined;
	}

	const flashes = await flashesAt(speed);

	if (flashes.length === 0 && (await flashesAt(FASTEST)).length === 0) {
		return { flashes, safeSpeed: FASTEST };
	}

	if ((await flashesAt(SLOWEST)).length > 0) {
		return { flashes, safeSpeed: undefined };
	}

	let safe = SLOWEST;
	let unsafe = flashes.length > 0 ? speed : FASTEST;

	for (let step = 0; step < SPEED_STEPS; step += 1) {
		const middle = (safe + unsafe) / 2;

		if ((await flashesAt(middle)).length === 0) {
			safe = middle;
		} else {
			unsafe = middle;
		}
	}

	return { flashes, safeSpeed: Math.floor(safe * 10) / 10 };
}

/**
 * Says what one stretch of flashing is.
 * @param flashing The stretch.
 * @returns A sentence with its seconds.
 */
export function flashText({ from_s, to_s, flashes_a_second, red }: Flashing): string {
	const times = `${flashes_a_second} times a second`;

	return `Flashes${red ? ' red' : ''} ${times} from ${from_s.toFixed(1)} s to ${to_s.toFixed(1)} s`;
}

/**
 * Looks for flashes in the shader among an addon's files, at the speed its manifest gives it.
 * @param files The addon's files.
 * @returns Why it must not be published, or undefined when it may be or holds no shader.
 */
export async function flashProblem(files: ZipFile[]): Promise<string | undefined> {
	const shader = shaderFileIn(files);

	if (!shader) {
		return undefined;
	}

	const folder = shader.name.slice(0, -SHADER_FILE.length);
	const manifest = files.find(({ name }) => name === `${folder}manifest.toml`);
	const { speed = 1 } = parseToml<{ speed?: number }>(manifest?.text ?? '');
	const code = shaderCode(shader);
	const flashesAt = await watchShader(code);
	const [first] = (await flashesAt?.(speed)) ?? [];

	return (
		first &&
		`${flashText(first)}. More than three can trigger a seizure, so it is not published.`
	);
}
