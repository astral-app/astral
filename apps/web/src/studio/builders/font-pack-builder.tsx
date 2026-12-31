import './builders.css';

import { For, Show, createMemo, createSignal } from 'solid-js';

import { Button } from '~/ui';

import {
	FACE_GROUPS,
	FONT_FACES,
	SYSTEM_FONTS,
	fontFileName,
	previewFamily,
	type FaceGroup,
	type FaceName,
	type FontFile,
	type FontPack,
} from './font-pack';
import { drawingIn, emptyDrawing } from './handwriting';
import { HandwritingDialog } from './handwriting-dialog';
import { pickFiles, readFile } from './icon-pack';
import { Details, Section } from './parts';
import { edit } from './editable';
import { hasEqualWidths } from './font-widths';

export type FontPackBuilderProps = { pack: FontPack };

const SAMPLES: Record<FaceGroup, string> = {
	text: 'The quick brown fox',
	italic: 'The quick brown fox',
	code: 'if (fox) { jump(1, 0); }',
	heading: 'The quick brown fox',
};

function sampleFamily(group: FaceGroup): string {
	const fallback = group === 'code' ? 'ui-monospace, monospace' : 'system-ui, sans-serif';

	return `"${previewFamily(group)}", ${fallback}`;
}

/**
 * The font pack form: details, then a PostScript name or uploaded file per face.
 * @param props The font pack, a store made by `editable`.
 * @returns The builder.
 */
export function FontPackBuilder(props: FontPackBuilderProps) {
	const [unevenFaces, setUnevenFaces] = createSignal<FaceName[]>([]);
	const [drawingOpen, setDrawingOpen] = createSignal(false);
	const drawing = createMemo(() => drawingIn(props.pack));

	function noteWidths(face: FaceName, isUneven: boolean) {
		setUnevenFaces((faces) => [
			...faces.filter((other) => other !== face),
			...(isUneven ? [face] : []),
		]);
	}

	async function toggleFile(face: FaceName, group: FaceGroup) {
		noteWidths(face, false);

		if (props.pack.faces[face].file) {
			edit(props.pack, (pack) => (pack.faces[face] = { name: '', file: null }));

			return;
		}

		const [file] = await pickFiles('.ttf,.otf,font/ttf,font/otf', false);

		if (!file) {
			return;
		}

		const packed = await readFile(file, file.type || 'font/ttf');

		edit(
			props.pack,
			(pack) =>
				(pack.faces[face] = {
					name: '',
					file: { ...packed, name: fontFileName(face, file.name) },
				}),
		);

		if (group === 'code') {
			noteWidths(face, !(await hasEqualWidths(packed.url)));
		}
	}

	function useFonts(fonts: Map<FaceName, FontFile>) {
		edit(props.pack, (pack) => {
			for (const [face, file] of fonts) {
				pack.faces[face] = { name: '', file };
			}
		});
	}

	return (
		<>
			<datalist id='system-font-list'>
				<For each={SYSTEM_FONTS}>{(name) => <option value={name} />}</For>
			</datalist>
			<Details addon={props.pack} />
			<Section
				title='Handwriting'
				help='Write each letter with your finger, a pen or the mouse.'
				wide
			>
				<Button
					class='builder-add'
					variant='secondary'
					size='sm'
					onClick={() => setDrawingOpen(true)}
				>
					{drawing() ? 'Change your letters' : 'Draw your own'}
				</Button>
			</Section>
			<Show when={drawingOpen()}>
				<HandwritingDialog
					name={props.pack.name}
					start={drawing() ?? emptyDrawing()}
					onClose={() => setDrawingOpen(false)}
					onSave={useFonts}
				/>
			</Show>
			<For each={FACE_GROUPS}>
				{(group) => (
					<Section title={group.title} help={group.help} wide>
						<div class='font-faces'>
							<For each={FONT_FACES.filter((entry) => entry.group === group.group)}>
								{(entry) => (
									<div class='font-face'>
										<div class='font-face-top'>
											<span class='builder-label'>
												{entry.label}{' '}
												<span class='builder-meta'>{entry.weight}</span>
											</span>
											<Button
												class='builder-add'
												variant='secondary'
												size='sm'
												onClick={() => toggleFile(entry.face, entry.group)}
											>
												{props.pack.faces[entry.face].file
													? 'Remove file'
													: 'Upload'}
											</Button>
										</div>
										<input
											class='builder-input'
											list='system-font-list'
											placeholder='PostScript name'
											aria-label={`${entry.label} font`}
											disabled={Boolean(props.pack.faces[entry.face].file)}
											value={
												props.pack.faces[entry.face].file?.name ??
												props.pack.faces[entry.face].name
											}
											onInput={(event) =>
												edit(
													props.pack,
													(pack) =>
														(pack.faces[entry.face] = {
															name: event.currentTarget.value.trim(),
															file: null,
														}),
												)
											}
										/>
										<span
											class='font-sample'
											style={{
												'font-family': sampleFamily(entry.group),
												'font-weight': String(entry.weight),
												'font-style': entry.italic ? 'italic' : 'normal',
											}}
										>
											{SAMPLES[entry.group]}
										</span>
										<Show when={unevenFaces().includes(entry.face)}>
											<span class='builder-meta' role='note'>
												The letters of this font are not equally wide, so
												code will not line up.
											</span>
										</Show>
									</div>
								)}
							</For>
						</div>
					</Section>
				)}
			</For>
		</>
	);
}
