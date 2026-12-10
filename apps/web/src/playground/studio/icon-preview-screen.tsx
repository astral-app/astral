import '~/playground/studio.css';

import { For } from 'solid-js';

import { Icon } from '~/playground/sim/icon';

import { PREVIEW_ROWS, type IconPack } from './icon-pack';

export type IconPreviewScreenProps = { pack: IconPack };

/**
 * The phone's Icons tab: a settings list drawn with the pack, then every icon it replaces.
 * @param props The icon pack.
 * @returns The screen.
 */
export function IconPreviewScreen(props: IconPreviewScreenProps) {
	function replaced(): string[] {
		return Object.keys(props.pack.icons);
	}

	return (
		<div class='screen icon-preview'>
			<div class='screen-header'>
				<span class='screen-title'>{props.pack.name || 'Icons'}</span>
			</div>
			<div class='settings-group'>
				<For each={PREVIEW_ROWS}>
					{(name) => (
						<div class='settings-row'>
							<Icon name={name} size={22} />
							<span class='settings-row-title'>
								{name.replace(/^ic_mana_/, '').replace(/_/g, ' ')}
							</span>
						</div>
					)}
				</For>
			</div>
			<div class='icon-preview-caption'>
				{replaced().length > 0 ? 'Your icons' : 'No icons replaced yet.'}
			</div>
			<div class='icon-preview-grid'>
				<For each={replaced()}>{(name) => <Icon name={name} size={30} />}</For>
			</div>
		</div>
	);
}
