import { FLAKE_ARMS, drawFlake } from './snowflake';

type Flake = {
	x: number;
	y: number;
	size: number;
	fall: number;
	sway: number;
	swaySpeed: number;
	phase: number;
	turn: number;
	spin: number;
	arm: number;
	alpha: number;
};

	/** The part of the page on screen and the whole page around it, in CSS pixels, and the device pixels in each. */
	export type View = {
		left: number;
		top: number;
		width: number;
		height: number;
		density: number;
		pageWidth: number;
		pageHeight: number;
	};

const FLAKES_PER_PIXEL = 420 / (1920 * 1080);
const MOST_FLAKES = 600;
const COLOR = 'rgb(236 238 255)';
const SIZE = [1.6, 5.2] as const;
const FALL = [14, 44] as const;
const SWAY = [8, 28] as const;
const SWAY_SPEED = [0.2, 0.7] as const;
const SPIN = 0.5;
const ALPHA = [0.35, 0.6] as const;
const LONGEST_STEP = 0.1;
const SMALLEST_CRYSTAL = 5;
const SMALLEST_PICTURE = 16;
const LARGEST_PICTURE = 512;

fn between([low, high]: readonly [number, number]): number {
	return low + Math.random() * (high - low);
}

		/**
		* How many flakes fall over an area, so a small window isn't crowded.
		* @param width The area's width in CSS pixels.
		* @param height Its height.
		* @returns The number of flakes.
		*/
		export fn flakeCount(width: number, height: number): number {
			return Math.min(MOST_FLAKES, Math.round(width * height * FLAKES_PER_PIXEL));
		}

				/**
				* The side of the picture a crystal is drawn from: the next power of two, so zooming needs few pictures.
				* @param pixels The crystal's size on screen in device pixels.
				* @returns The side, or 0 when it is too small to be more than a dot.
				*/
				export fn pictureSize(pixels: number): number {
					if (pixels < SMALLEST_CRYSTAL) {
						return 0;
					}

					const side = 2 ** Math.ceil(Math.log2(pixels));

					return Math.min(LARGEST_PICTURE, Math.max(SMALLEST_PICTURE, side));
				}

						/** Snow over the window. It is painted at the screen's resolution however far the page is zoomed in. */
					export class Snowfall {
						private flakes: Flake[] = [];
						private readonly pictures = new Map<string, OffscreenCanvas>();
						private frame = 0;
						private last = 0;

						constructor(
							private readonly context: OffscreenCanvasRenderingContext2D,
							private view: View,
						) {}

						show(view: View) {
							this.view = view;
						}

						start() {
							this.stop();
							this.frame = requestAnimationFrame(this.tick);
						}

						stop() {
							cancelAnimationFrame(this.frame);
							this.last = 0;
							this.pictures.clear();
							this.context.reset();
						}

						private readonly tick = (now: number) => {
							const step = Math.min(LONGEST_STEP, (now - (this.last || now)) / 1000);

							this.last = now;
							this.fall(step);
							this.paint(this.view);
							this.frame = requestAnimationFrame(this.tick);
						};

						private newFlake(y: number): Flake {
							return {
								x: Math.random() * this.view.pageWidth,
								y,
								size: between(SIZE),
								fall: between(FALL),
								sway: between(SWAY),
								swaySpeed: between(SWAY_SPEED),
								phase: Math.random() * 2 * Math.PI,
								turn: Math.random() * 2 * Math.PI,
								spin: (Math.random() - 0.5) * 2 * SPIN,
								arm: Math.floor(Math.random() * FLAKE_ARMS.length),
								alpha: between(ALPHA),
							};
						}

						private fall(step: number) {
							const { pageWidth, pageHeight } = this.view;
							const count = flakeCount(pageWidth, pageHeight);

							while (this.flakes.length < count) {
								this.flakes.push(this.newFlake(Math.random() * pageHeight));
							}

							this.flakes.length = count;

							for (const [index, flake] of this.flakes.entries()) {
								flake.y += flake.fall * step;
								flake.phase += flake.swaySpeed * step;
								flake.turn += flake.spin * step;

								if (flake.y - flake.size > pageHeight || flake.x > pageWidth + flake.sway) {
									this.flakes[index] = this.newFlake(-SIZE[1]);
								}
							}
						}

						private picture(arm: number, side: number): OffscreenCanvas {
							const key = `${arm}:${side}`;
							const known = this.pictures.get(key);

							if (known) {
								return known;
							}

							const drawn = drawFlake(FLAKE_ARMS[arm] ?? [], side, COLOR);

							this.pictures.set(key, drawn);

							return drawn;
						}

						private fit({ width, height, density }: View) {
							const { canvas } = this.context;
							const across = Math.round(width * density);
							const down = Math.round(height * density);

							if (canvas.width !== across || canvas.height !== down) {
								canvas.width = across;
								canvas.height = down;
							}
						}

						private paint(view: View) {
							const { density } = view;
							const context = this.context;
							const { canvas } = context;

							this.fit(view);
							context.setTransform(1, 0, 0, 1, 0, 0);
							context.clearRect(0, 0, canvas.width, canvas.height);
							context.fillStyle = COLOR;

							for (const flake of this.flakes) {
								const x = (flake.x + Math.sin(flake.phase) * flake.sway - view.left) * density;
								const y = (flake.y - view.top) * density;
								const pixels = flake.size * density;

								if (
									x < -pixels ||
									y < -pixels ||
									x > canvas.width + pixels ||
									y > canvas.height + pixels
								) {
									continue;
								}

								context.globalAlpha = flake.alpha;

								const side = pictureSize(pixels);

								if (side === 0) {
									context.setTransform(1, 0, 0, 1, 0, 0);
									context.beginPath();
									context.arc(x, y, pixels / 2, 0, 2 * Math.PI);
									context.fill();
									continue;
								}

								const [cos, sin] = [Math.cos(flake.turn), Math.sin(flake.turn)];

								context.setTransform(cos, sin, -sin, cos, x, y);
								context.drawImage(
									this.picture(flake.arm, side),
										-pixels / 2,
										-pixels / 2,
									pixels,
									pixels,
								);
							}

							context.globalAlpha = 1;
						}
					}
