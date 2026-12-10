import { Link } from '@tanstack/solid-router';

import { CodeBlock } from '~/docs/blocks';
import { docLink } from '~/site/doc-link';
import { links } from '~/site/data';

const counter = `local b = astral.ui.build

-- What the sheet shows
local fn view(state)
	return {
		title = "Counter",
		items = { b.heading(tostring(state.count)) },
		footer = { b.button("Add", "add") },
	}
end

-- What its buttons do
local actions = {
	add = |state| -> { count = state.count + 1 },
}

astral.ui.mount(view, { count = 0 }, actions)`;

/**
 * The landing page's band for plugin developers.
 * @returns The section.
 */
export function DevBand() {
	return (
		<section class='devband'>
			<div class='wrap devband-inner'>
				<div class='devband-copy'>
					<p class='eyebrow'>Developers</p>
					<h2>Build your own</h2>
					<p>
						Plugins are written in Pluto, a friendlier Lua. Try one in the browser on a
						simulated Discord, then hot-reload it on your phone.
					</p>
					<div class='devband-actions'>
						<a href={links.playground} data-variant='primary'>
							Open the playground
						</a>
						<Link {...docLink('developer', 'first-plugin')} data-variant='secondary'>
							Read the guide
						</Link>
					</div>
				</div>
				<CodeBlock code={counter} title='main.lua' />
			</div>
		</section>
	);
}
