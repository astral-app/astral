import { For } from 'solid-js';

import { GUIDES, PAD, unitsAt, type Stroke } from './handwriting';

export type DrawingPadProps = {
	letter: string;
	strokes: Stroke[];
	pen: number;
	onStroke: (stroke: Stroke) => void;
};

const VIEW = `0 ${-PAD.top} ${PAD.width} ${PAD.top - PAD.bottom}`;

function lineOf(stroke: Stroke): string {
	const pairs: string[] = [];

	for (let index = 0; index + 1 < stroke.length; index += 2) {
		pairs.push(`${stroke[index]} ${-stroke[index + 1]}`);
	}

	return `M${pairs.length === 1 ? [...pairs, ...pairs].join('L') : pairs.join('L')}`;
}

/**
 * The paper one letter is drawn on, with a finger, a pen or the mouse.
 * @param props The letter, what is drawn of it and what a finished stroke does.
 * @returns The pad.
 */
export function DrawingPad(props: DrawingPadProps) {
	let paper!: SVGSVGElement;
	let line!: SVGPathElement;
	let pointer: number | undefined;
	let stroke: Stroke = [];

	function add(event: PointerEvent) {
		const area = paper.getBoundingClientRect();
		const moves = event.getCoalescedEvents?.() ?? [];

		for (const move of moves.length > 0 ? moves : [event]) {
			stroke.push(
				...unitsAt(
					(move.clientX - area.left) / area.width,
					(move.clientY - area.top) / area.height,
				),
			);
		}

		line.setAttribute('d', lineOf(stroke));
	}

	function start(event: PointerEvent) {
		if (pointer !== undefined || event.button !== 0) {
			return;
		}

		event.preventDefault();
		pointer = event.pointerId;
		stroke = [];
		paper.setPointerCapture(event.pointerId);
		add(event);
	}

	function move(event: PointerEvent) {
		if (event.pointerId === pointer) {
			add(event);
		}
	}

	function finish(event: PointerEvent) {
		if (event.pointerId !== pointer) {
			return;
		}

		pointer = undefined;
		line.removeAttribute('d');
		props.onStroke(stroke);
	}

	function cancel(event: PointerEvent) {
		if (event.pointerId === pointer) {
			pointer = undefined;
			line.removeAttribute('d');
		}
	}

	return (
		<svg
			ref={(element) => (paper = element)}
			class='hand-pad'
			viewBox={VIEW}
			role='img'
			aria-label={`Draw ${props.letter} here`}
			onPointerDown={start}
			onPointerMove={move}
			onPointerUp={finish}
			onPointerCancel={cancel}
		>
			<text class='hand-model' x={PAD.width / 2} y='0'>
				{props.letter}
			</text>
			<For each={GUIDES}>
				{(guide) => (
					<line class='hand-guide' x1='0' x2={PAD.width} y1={-guide.y} y2={-guide.y} />
				)}
			</For>
			<For each={props.strokes}>
				{(drawn) => <path class='hand-ink' d={lineOf(drawn)} stroke-width={props.pen} />}
			</For>
			<path ref={(element) => (line = element)} class='hand-ink' stroke-width={props.pen} />
		</svg>
	);
}
