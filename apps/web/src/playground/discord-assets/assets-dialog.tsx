import {
	Dialog,
	DialogBackdrop,
	DialogClose,
	DialogContent,
	DialogTitle,
} from '@ui-sdk/solid/dialog';
import { For, Match, Switch, createMemo, createSignal } from 'solid-js';

import { LottieView } from '../sim/lottie-view';
import { RiveView } from '../sim/rive-view';

import { assetNode, discordAssetUrl } from './assets';
import { DISCORD_ASSETS, type DiscordAssetKind } from './names';

export type AssetsDialogProps = {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	insert: (text: string) => void;
};

type TileProps = { kind: DiscordAssetKind; name: string; pick: () => void };

const SECTIONS: { kind: DiscordAssetKind; label: string }[] = [
	{ kind: 'lottie', label: 'Lottie' },
	{ kind: 'rive', label: 'Rive' },
	{ kind: 'svg', label: 'SVG' },
];

/**
 * One asset, playing or drawn, with its name.
 * @param props The asset and what a click does.
 * @returns The tile.
 */
function AssetTile(props: TileProps) {
	return (
		<li>
			<button
				type='button'
				class='pg-asset'
				title={`Insert ${props.name}`}
				onClick={() => props.pick()}
			>
				<span class='pg-asset-art'>
					<Switch>
						<Match when={props.kind === 'lottie'}>
							<LottieView
								src={discordAssetUrl('lottie', props.name)}
								style='width:100%;height:100%'
							/>
						</Match>
						<Match when={props.kind === 'rive'}>
							<RiveView
								props={{ src: `res://${props.name}` }}
								style='width:100%;height:100%'
							/>
						</Match>
						<Match when={props.kind === 'svg'}>
							<img src={discordAssetUrl('svg', props.name)} alt='' loading='lazy' />
						</Match>
					</Switch>
				</span>
				<span class='pg-asset-name'>{props.name}</span>
			</button>
		</li>
	);
}

/**
 * Discord's bundled Lottie, Rive and SVG assets; picking one inserts the node that shows it.
 * @param props Whether it's open and where the node goes.
 * @returns The dialog.
 */
export function AssetsDialog(props: AssetsDialogProps) {
	const [query, setQuery] = createSignal('');
	const matching = createMemo(() => {
		const needle = query().trim().toLowerCase();

		return SECTIONS.map((section) => ({
			...section,
			names: DISCORD_ASSETS[section.kind].filter((name) =>
				name.toLowerCase().includes(needle),
			),
		})).filter((section) => section.names.length > 0);
	});

	function pick(kind: DiscordAssetKind, name: string) {
		props.insert(assetNode(kind, name));
		props.onOpenChange(false);
	}

	return (
		<Dialog open={props.open} onOpenChange={(open) => props.onOpenChange(open)}>
			<DialogBackdrop />
			<DialogContent class='pg-project pg-assets'>
				<header class='pg-project-head'>
					<DialogTitle class='pg-project-title'>Discord assets</DialogTitle>
				</header>
				<input
					class='pg-input'
					placeholder='Filter by name'
					value={query()}
					onInput={(event) => setQuery(event.currentTarget.value)}
				/>
				<For each={matching()}>
					{(section) => (
						<section aria-label={section.label}>
							<h3 class='pg-section-label'>
								{section.label}{' '}
								<span class='pg-asset-count'>{section.names.length}</span>
							</h3>
							<ul class='pg-asset-grid'>
								<For each={section.names}>
									{(name) => (
										<AssetTile
											kind={section.kind}
											name={name}
											pick={() => pick(section.kind, name)}
										/>
									)}
								</For>
							</ul>
						</section>
					)}
				</For>
				<footer class='pg-project-foot'>
					<DialogClose data-variant='secondary' data-size='sm' class='pg-btn'>
						Close
					</DialogClose>
				</footer>
			</DialogContent>
		</Dialog>
	);
}
