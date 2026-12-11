import {
	ScrollArea,
	ScrollAreaContent,
	ScrollAreaScrollbar,
	ScrollAreaThumb,
	ScrollAreaViewport,
} from '@ui-sdk/solid/scroll-area';
import type { JSX } from '@solidjs/web';

type ScrollPaneProps = { class?: string; contentClass?: string; children: JSX.Element };

/**
 * A vertical scroller whose scrollbar floats over the content on every platform, Windows included,
 * and whose edges fade while there is more to scroll.
 * @param props The root's class, the content's class and the content.
 * @returns The scroller.
 */
export function ScrollPane(props: ScrollPaneProps) {
	return (
		<ScrollArea class={`scroll-pane ${props.class ?? ''}`} type='hover'>
			<ScrollAreaViewport class='scroll-pane-viewport'>
				<ScrollAreaContent class={props.contentClass}>{props.children}</ScrollAreaContent>
			</ScrollAreaViewport>
			<ScrollAreaScrollbar orientation='vertical'>
				<ScrollAreaThumb />
			</ScrollAreaScrollbar>
		</ScrollArea>
	);
}
