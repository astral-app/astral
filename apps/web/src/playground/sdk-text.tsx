import { For } from 'solid-js';
import { sdkLinks } from 'virtual:astral-docs/sdk-links';

const SDK_NAME = /(astral(?:\.[A-Za-z_]\w*)+)/;

/**
 * The docs URL for the first documented `astral.*` function a message names.
 * @param text An error or log message.
 * @returns The docs path, or undefined when it names none.
 */
export function sdkLinkIn(text: string): string | undefined {
	for (const part of text.split(SDK_NAME))
		if (sdkLinks[part]) {
			return sdkLinks[part];
		}

	return undefined;
}

/**
 * Message text whose documented `astral.*` function names link to their SDK reference.
 * @param props The text.
 * @returns The linked text.
 */
export function SdkText(props: { text: string }) {
	return (
		<For each={props.text.split(SDK_NAME)}>
			{(part) =>
				sdkLinks[part] ? (
					<a class='sdk-link' href={sdkLinks[part]} target='_blank' rel='noopener'>
						{part}
					</a>
				) : (
					part
				)
			}
		</For>
	);
}
