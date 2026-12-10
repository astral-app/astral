import '~/addons/addons.css';
import './shelf.css';

import { Link } from '@tanstack/solid-router';
import { For } from 'solid-js';

import { pluginCount, tabPool } from '~/addons/catalog';
import { ArrowRightIcon } from '~/ui/icons';
import { AddonGlyph } from '~/addons/card';

const BrowseAll = () => (
	<Link to='/addons/plugins' data-variant='primary'>
		<span>Browse all {pluginCount} plugins</span>
		<ArrowRightIcon />
	</Link>
);

// Every plugin, in three slow rows that drift past in turns, so the count reads as something you can see.
function Drift() {
	const plugins = tabPool('plugins');
	const third = Math.ceil(plugins.length / 3);
	const rows = [0, 1, 2].map((row) => plugins.slice(row * third, (row + 1) * third));

	return (
		<>
			<div class='wrap section-head'>
				<p class='eyebrow'>Plugins</p>
				<h2>{pluginCount} plugins and counting</h2>
				<p>
					Turn on the ones you like, right inside Discord. Turn them off just as easily.
				</p>
			</div>
			<div class='drift'>
				<For each={rows}>
					{(row) => (
						<div class='drift-row'>
							{/* The second copy makes the loop seamless; it is only there to be seen. */}
							<For each={[false, true]}>
								{(copy) => (
									<div class='drift-run' aria-hidden={copy ? 'true' : undefined}>
										<For each={row}>
											{(addon) => (
												<Link
													to='/addons/$id'
													params={{ id: addon.id }}
													class='drift-chip'
													tabindex={copy ? -1 : undefined}
												>
													<AddonGlyph addon={addon} />
													{addon.name}
												</Link>
											)}
										</For>
									</div>
								)}
							</For>
						</div>
					)}
				</For>
			</div>
			<div class='shelf-more'>
				<BrowseAll />
			</div>
		</>
	);
}

/**
 * The landing page's plugin shelf, with the plugin count.
 * @returns The section.
 */
export function PluginShelf() {
	return (
		<section class='shelf'>
			<Drift />
		</section>
	);
}
