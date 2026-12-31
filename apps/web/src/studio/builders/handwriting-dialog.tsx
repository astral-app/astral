import {
	Dialog,
	DialogBackdrop,
	DialogClose,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Show, createEffect, createSignal, onCleanup } from 'solid-js';

import { Button } from '~/ui';

import { DrawingPad } from './drawing-pad';
import type { FaceName, FontFile } from './font-pack';
import {
	LETTERS,
	handwritingFonts,
	isDrawn,
	nextMissing,
	type Drawing,
	type Stroke,
} from './handwriting';
import { Field, Range } from './parts';

export type HandwritingDialogProps = {
	name: string;
	start: Drawing;
	onClose: () => void;
	onSave: (fonts: Map<FaceName, FontFile>) => void;
};

const PREVIEW_DELAY_MS = 300;
const PREVIEW_FAMILY = 'astral-handwriting';
const PREVIEW_WEIGHTS = { normal: 400, bold: 700 } as const;
const PERCENT = 100;
const THINNEST_PEN = 30;
const THICKEST_PEN = 140;
const PHONES = [
	{ label: 'iPhone', font: '-apple-system' },
	{ label: 'Android', font: 'Roboto' },
];

function widthIn(font: string): number {
	const canvas = document.createElement('canvas').getContext('2d')!;

	canvas.font = `100px ${font}`;

	return canvas.measureText(LETTERS.join('')).width;
}

function isInstalled(font: string): boolean {
	return widthIn(`${font}, monospace`) !== widthIn('monospace');
}

function previewRules(fonts: Map<FaceName, FontFile>): string {
	return Object.entries(PREVIEW_WEIGHTS)
		.map(
			([face, weight]) =>
				`@font-face { font-family: "${PREVIEW_FAMILY}"; font-weight: ${weight}; src: url("${fonts.get(face as FaceName)?.url}"); }`,
		)
		.join('\n');
}

function forget(fonts: Map<FaceName, FontFile>) {
	for (const { url } of fonts.values()) {
		URL.revokeObjectURL(url);
	}
}

/**
 * Draws a font one letter at a time.
 * @param props The pack's name, the drawing to go on with and what saving does.
 * @returns The dialog, open while it's mounted.
 */
export function HandwritingDialog(props: HandwritingDialogProps) {
	const [drawing, setDrawing] = createSignal<Drawing>(props.start);
	const [letter, setLetter] = createSignal(
		nextMissing(props.start, LETTERS[LETTERS.length - 1]) ?? LETTERS[0],
	);
	const [rules, setRules] = createSignal('');
	const [failure, setFailure] = createSignal('');
	let shown = new Map<FaceName, FontFile>();

	const strokes = () => drawing().letters[letter()] ?? [];
	const skipped = () => LETTERS.filter((each) => !isDrawn(drawing(), each));

	function setStrokes(next: Stroke[]) {
		const { [letter()]: _, ...others } = drawing().letters;

		setDrawing({
			...drawing(),
			letters: next.length > 0 ? { ...others, [letter()]: next } : others,
		});
	}

	function step(by: number) {
		const index = LETTERS.indexOf(letter()) + by;

		setLetter(LETTERS[(index + LETTERS.length) % LETTERS.length]);
	}

	function preview(current: Drawing) {
		try {
			const fonts = handwritingFonts(props.name, current);

			forget(shown);
			shown = fonts;
			setRules(previewRules(fonts));
			setFailure('');
		} catch (error) {
			setFailure((error as Error).message);
		}
	}

	createEffect(drawing, (current) => {
		const waiting = setTimeout(() => preview(current), PREVIEW_DELAY_MS);

		return () => clearTimeout(waiting);
	});
	onCleanup(() => forget(shown));

	function save() {
		try {
			props.onSave(handwritingFonts(props.name, drawing()));
			props.onClose();
		} catch (error) {
			setFailure((error as Error).message);
		}
	}

	return (
		<Dialog open onOpenChange={(open) => !open && props.onClose()}>
			<DialogBackdrop />
			<DialogContent class='pg-project hand-dialog'>
				<style>{rules()}</style>
				<header class='pg-project-head'>
					<DialogTitle class='pg-project-title'>Draw your own font</DialogTitle>
					<span class='builder-meta'>
						{LETTERS.length - skipped().length} of {LETTERS.length}
					</span>
				</header>
				<DialogDescription class='builder-meta'>
					Trace the letter or write it your way. Letters that you skip come from the
					phone's own font.
				</DialogDescription>
				<DrawingPad
					letter={letter()}
					strokes={strokes()}
					pen={drawing().pen}
					onStroke={(stroke) => setStrokes([...strokes(), stroke])}
				/>
				<div class='hand-actions'>
					<Button variant='secondary' size='sm' onClick={() => step(-1)}>
						Back
					</Button>
					<Button
						variant='secondary'
						size='sm'
						disabled={strokes().length === 0}
						onClick={() => setStrokes(strokes().slice(0, -1))}
					>
						Undo line
					</Button>
					<Button
						variant='secondary'
						size='sm'
						disabled={strokes().length === 0}
						onClick={() => setStrokes([])}
					>
						Clear
					</Button>
					<Button size='sm' onClick={() => step(1)}>
						{strokes().length > 0 ? 'Next' : 'Skip'}
					</Button>
				</div>
				<div class='hand-letters' role='group' aria-label='Letters'>
					<For each={LETTERS}>
						{(each) => (
							<button
								type='button'
								class='hand-letter'
								aria-current={each === letter() ? 'true' : undefined}
								data-drawn={isDrawn(drawing(), each) ? '' : undefined}
								onClick={() => setLetter(each)}
							>
								{each}
							</button>
						)}
					</For>
				</div>
				<Field label='Pen'>
					<Range
						label='Pen'
						min={THINNEST_PEN / PERCENT}
						max={THICKEST_PEN / PERCENT}
						value={drawing().pen / PERCENT}
						onChange={(pen) =>
							setDrawing({ ...drawing(), pen: Math.round(pen * PERCENT) })
						}
					/>
				</Field>
				<Field label='Bold'>
					<Range
						label='Bold'
						value={drawing().bold / PERCENT}
						onChange={(bold) =>
							setDrawing({ ...drawing(), bold: Math.round(bold * PERCENT) })
						}
					/>
				</Field>
				<For each={PHONES}>
					{(phone) => (
						<div class='hand-sample'>
							<span class='builder-meta'>
								{phone.label}
								{isInstalled(phone.font)
									? ''
									: ', whose own font is missing here, so a similar one stands in'}
							</span>
							<p
								style={{
									'font-family': `"${PREVIEW_FAMILY}", ${phone.font}, sans-serif`,
								}}
							>
								The quick brown fox jumps, <b>over 13 lazy dogs!</b> 🦊 Привет
							</p>
							<Show when={skipped().length > 0}>
								<p class='builder-meta'>
									Skipped:{' '}
									<span style={{ 'font-family': `${phone.font}, sans-serif` }}>
										{skipped().join(' ')}
									</span>
								</p>
							</Show>
						</div>
					)}
				</For>
				<Show when={failure()}>
					<p class='builder-meta' role='alert'>
						{failure()}
					</p>
				</Show>
				<footer class='pg-project-foot'>
					<DialogClose data-variant='secondary' data-size='sm' class='pg-btn'>
						Cancel
					</DialogClose>
					<Button size='sm' disabled={skipped().length === LETTERS.length} onClick={save}>
						Use this font
					</Button>
				</footer>
			</DialogContent>
		</Dialog>
	);
}
