import { Show, createMemo, onCleanup } from 'solid-js';

import { Button } from '~/ui';
import type { AddonFile } from '~/studio/workspace/addon-files';
import { isPicture, mediaType } from '~/studio/workspace/plugin-media';

type MediaPreviewProps = { file: AddonFile; onReplace: () => void };

const KILOBYTE = 1024;

function sizeOf(bytes: Uint8Array): string {
	return `${(bytes.length / KILOBYTE).toFixed(1)} kB`;
}

/**
 * Shows a plugin's picture, or plays its sound, where the editor shows code.
 * @param props The file, and what replaces it with another.
 * @returns The preview.
 */
export function MediaPreview(props: MediaPreviewProps) {
	const address = createMemo(() => {
		const url = URL.createObjectURL(
			new Blob([props.file.bytes], { type: mediaType(props.file.name) }),
		);

		onCleanup(() => URL.revokeObjectURL(url));

		return url;
	});

	return (
		<div class='media-preview'>
			<Show
				when={isPicture(props.file.name)}
				fallback={<audio controls src={address()} aria-label={props.file.name} />}
			>
				<img src={address()} alt={props.file.name} />
			</Show>
			<p>
				{sizeOf(props.file.bytes)}. In the code it is <code>"{props.file.name}"</code>.
			</p>
			<Button variant='secondary' onClick={() => props.onReplace()}>
				Replace…
			</Button>
		</div>
	);
}
