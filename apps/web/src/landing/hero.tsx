// Here, not in the route file: a route file's CSS ships with the root bundle on every page.
import './landing.css';

import { Link } from '@tanstack/solid-router';

import { DownloadIcon, GridIcon, PaletteIcon, PlugIcon, SmileIcon } from '~/ui/icons';
import { assets } from '~/site/data';

import { StarSky } from './stars';

// Matches .phone's width in landing.css. Each phone gets fetchpriority='high': as they rise in, any of the three can be the LCP element.
const phoneSizes = '(max-width: 600px) 40vw, clamp(190px, 25vw, 300px)';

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
					fetchpriority='high'
					src={assets.settingsShot.src}
					srcset={assets.settingsShot.srcset}
					sizes={phoneSizes}
					alt=''
					width='640'
					height='1307'
				/>
				<img
					class='phone phone-center'
					fetchpriority='high'
					src={assets.pluginsShot.src}
					srcset={assets.pluginsShot.srcset}
					sizes={phoneSizes}
					alt=''
					width='640'
					height='1307'
				/>
				<img
					class='phone phone-right'
					fetchpriority='high'
					src={assets.marketplaceShot.src}
					srcset={assets.marketplaceShot.srcset}
					sizes={phoneSizes}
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
