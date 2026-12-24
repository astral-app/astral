import { For } from 'solid-js';

import type { PhoenixNode } from '~/studio/engine/preview';

import { pieceAttributes, piecesOf } from './spoken';

/**
 * The words of a text the canvas draws, unseen, so a screen reader reads them where they are.
 * @param props The text's node.
 * @returns The words, with a stop on each link.
 */
export function SpokenText(props: { node: PhoenixNode }) {
	return (
		<span class='spoken-text'>
			<For each={piecesOf(props.node)} keyed={false}>
				{(piece) => <span {...pieceAttributes(piece())}>{piece().text}</span>}
			</For>
		</span>
	);
}
