import './builders.css';

import { For } from 'solid-js';

import { Button } from '~/ui';

import {
	FONT_FACES,
	PREVIEW_FAMILY,
	SYSTEM_FONTS,
	fontFileName,
	type FaceName,
	type FontPack,
} from './font-pack';
import { pickFiles, readFile } from './icon-pack';
import { Details, Section } from './parts';
import { edit } from './editable';

export type FontPackBuilderProps = { pack: FontPack };

/**
 * The font pack form: details, then a PostScript name or uploaded file per weight.
 * @param props The font pack, a store made by `editable`.
 * @returns The builder.
 */
export function FontPackBuilder(props: FontPackBuilderProps) {
	async function toggleFile(face: FaceName) {
		const current = props.pack.faces[face];

		if (current.file) {
			URL.revokeObjectURL(current.file.url);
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
	}

	return (
		<>
			<datalist id='system-font-list'>
				<For each={SYSTEM_FONTS}>{(name) => <option value={name} />}</For>
			</datalist>
			<Details addon={props.pack} />
			<Section
				title='Faces'
				help="Name an iOS font or upload a .ttf or .otf. Empty weights keep Discord's."
				wide
			>
				<div class='font-faces'>
					<For each={FONT_FACES}>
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
										onClick={() => toggleFile(entry.face)}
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
										'font-family': `"${PREVIEW_FAMILY}", system-ui, sans-serif`,
										'font-weight': String(entry.weight),
									}}
								>
									The quick brown fox
								</span>
							</div>
						)}
					</For>
				</div>
			</Section>
		</>
	);
}
