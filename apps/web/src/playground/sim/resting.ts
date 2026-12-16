import type { PhoenixNode } from '~/playground/engine/preview';

type Props = PhoenixNode['props'];

const CONTROLS_HEIGHT = 793;
const SHOWN_CONTROLS = 114;
const PICKER_HEIGHT = 262;
const PICKER_TOP = 475;
const HOME_INDICATOR_GAP = 23;
const SEGMENT = 'xp-tabs-control:segment:';

const VOICE_PANEL: Record<string, Props> = {
	'voice-panel-drawer': { translateY: 0 },
	'voice-panel-shade': { opacity: 1 },
	'voice-panel-controls-pan': { translateY: CONTROLS_HEIGHT - SHOWN_CONTROLS },
};
const EMOJI_PICKER: Record<string, Props> = {
	'keyboard-slot': { height: PICKER_HEIGHT - HOME_INDICATOR_GAP },
	'xp-layer': { height: PICKER_HEIGHT, translateY: PICKER_TOP },
};

function idOf(node: PhoenixNode): string {
	const id = node.props.accessibilityId;

	return typeof id === 'string' ? id : '';
}

function withProps(node: PhoenixNode, props: Props): PhoenixNode {
	return { ...node, props: { ...node.props, ...props } };
}

function atRest(tree: PhoenixNode, places: Record<string, Props>): PhoenixNode {
	const children = tree.children.map((child) => atRest(child, places));

	return { ...withProps(tree, places[idOf(tree)] ?? {}), children };
}

function withSelectedTab(tree: PhoenixNode): PhoenixNode {
	const children = tree.children.map(withSelectedTab);
	const [pill, ...tabs] = children;
	const selected = tabs.find(
		(tab) => idOf(tab).startsWith(SEGMENT) && tab.props.accessibilitySelected === true,
	);

	return {
		...tree,
		children:
			pill && selected
				? [withProps(pill, { width: selected.props.minWidth }), ...tabs]
				: children,
	};
}

/**
 * Rests the voice panel where its opening animation ends; the capture caught it on the way up.
 * @param tree The captured screen.
 * @returns The screen with the panel open.
 */
export function withOpenVoicePanel(tree: PhoenixNode): PhoenixNode {
	return atRest(tree, VOICE_PANEL);
}

/**
 * Rests the emoji picker where its opening animation ends, with the composer above it.
 * @param tree The captured screen.
 * @returns The screen with the picker open.
 */
export function withOpenEmojiPicker(tree: PhoenixNode): PhoenixNode {
	return withSelectedTab(atRest(tree, EMOJI_PICKER));
}
