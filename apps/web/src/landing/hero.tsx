import { Link } from '@tanstack/solid-router';

import { DownloadIcon, GridIcon, PaletteIcon, PlugIcon, SmileIcon } from '~/ui/icons';
import { assets } from '~/site/data';

import { StarSky } from './stars';

/**
 * The landing page hero: tagline, install button and phone showcase, under a starry sky.
 * @returns The section.
 */
export function Hero() {
	return (
		<section class='hero'>
			<StarSky />
			<div class='wrap hero-inner'>
				<h1 class='hero-tag'>
					Make Discord feel <span class='pill'>yours</span>
				</h1>
				<p class='hero-sub'>Available on iOS and Android.</p>
				<div class='hero-actions'>
					<Link to='/install' data-variant='primary' data-size='lg'>
						<DownloadIcon />
						<span>Install</span>
					</Link>
					<Link to='/addons/plugins' data-variant='secondary' data-size='lg'>
						Browse addons
					</Link>
				</div>
			</div>
			<div class='showcase' aria-hidden='true'>
				<img
					class='phone phone-left'
					src={assets.settingsShot}
					alt=''
					width='640'
					height='1307'
				/>
				<img
					class='phone phone-center'
					src={assets.pluginsShot}
					alt=''
					width='640'
					height='1307'
				/>
				<img
					class='phone phone-right'
					src={assets.marketplaceShot}
					alt=''
					width='640'
					height='1307'
				/>
				<div class='floaters'>
					<span>
						<PlugIcon />
						Lua plugins
					</span>
					<span>
						<PaletteIcon />
						Themes
					</span>
					<span>
						<GridIcon />
						Icon packs
					</span>
					<span>
						<SmileIcon />
						Emoji packs
					</span>
				</div>
			</div>
		</section>
	);
}
