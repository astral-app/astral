import type { PhoenixNode } from '~/playground/engine/preview';

const CONTROLS_HEIGHT = 793;
const SHOWN_CONTROLS = 114;

const RESTING: Record<string, PhoenixNode['props']> = {
	'voice-panel-drawer': { translateY: 0 },
	'voice-panel-shade': { opacity: 1 },
	'voice-panel-controls-pan': { translateY: CONTROLS_HEIGHT - SHOWN_CONTROLS },
};

/**
 * Rests the voice panel where its opening animation ends; the capture caught it on the way up.
 * @param tree The captured screen.
 * @returns The screen with the panel open.
 */
export function withOpenVoicePanel(tree: PhoenixNode): PhoenixNode {
	const id = tree.props.accessibilityId;
	const rest = typeof id === 'string' ? RESTING[id] : undefined;

	return {
		...tree,
		props: rest ? { ...tree.props, ...rest } : tree.props,
		children: tree.children.map(withOpenVoicePanel),
	};
}
