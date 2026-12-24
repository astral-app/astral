export type Stroke = { from: readonly [number, number]; to: readonly [number, number] };
type Branch = { at: number; length: number };

const ARMS = 6;
const BRANCH_ANGLE = Math.PI / 3;
const STROKE_WIDTH = 0.075;
const PADDING = 1.08;

const BRANCHES: readonly (readonly Branch[])[] = [
	[
		{ at: 0.4, length: 0.3 },
		{ at: 0.68, length: 0.22 },
	],
	[
		{ at: 0.3, length: 0.18 },
		{ at: 0.52, length: 0.34 },
		{ at: 0.76, length: 0.18 },
	],
	[{ at: 0.62, length: 0.36 }],
	[
		{ at: 0.24, length: 0.24 },
		{ at: 0.46, length: 0.2 },
		{ at: 0.66, length: 0.16 },
		{ at: 0.84, length: 0.1 },
	],
	[
		{ at: 0.5, length: 0.2 },
		{ at: 0.86, length: 0.26 },
	],
];

function branchStrokes({ at, length }: Branch): Stroke[] {
	return [-1, 1].map((side) => ({
		from: [at, 0],
		to: [at + Math.cos(BRANCH_ANGLE) * length, side * Math.sin(BRANCH_ANGLE) * length],
	}));
}

/** One arm of every kind of flake. */
export const FLAKE_ARMS: readonly (readonly Stroke[])[] = BRANCHES.map((branches) => [
	{ from: [0, 0], to: [1, 0] },
	...branches.flatMap(branchStrokes),
]);

/**
 * Draws one crystal into a square picture.
 * @param arm The flake's arm.
 * @param size The picture's side in device pixels.
 * @param color The crystal's colour.
 * @returns The picture.
 */
export function drawFlake(arm: readonly Stroke[], size: number, color: string): HTMLCanvasElement {
	const picture = document.createElement('canvas');

	picture.width = size;
	picture.height = size;

	const context = picture.getContext('2d');

	if (!context) {
		return picture;
	}

	const radius = size / 2 / PADDING;

	context.translate(size / 2, size / 2);
	context.scale(radius, radius);
	context.lineWidth = STROKE_WIDTH;
	context.lineCap = 'round';
	context.strokeStyle = color;
	context.beginPath();

	for (let turn = 0; turn < ARMS; turn += 1) {
		const angle = (turn * 2 * Math.PI) / ARMS;
		const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
		const place = ([along, across]: readonly [number, number]) =>
			[along * cos - across * sin, along * sin + across * cos] as const;

		for (const { from, to } of arm) {
			context.moveTo(...place(from));
			context.lineTo(...place(to));
		}
	}

	context.stroke();

	return picture;
}
