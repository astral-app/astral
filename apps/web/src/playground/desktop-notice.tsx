import './desktop-notice.css';

import { createSignal, onSettled } from 'solid-js';
import { Link } from '@tanstack/solid-router';

import { assets } from '~/site/data';

/** Narrower than this, the playground's editor and phone don't fit side by side. */
const NARROW_QUERY = '(max-width: 899px)';

/**
 * Follows whether the window is too narrow for the playground. Reads the width at once, so the app never mounts first.
 * @returns Whether the window is narrow now.
 */
export function createNarrowWindow() {
	const list = typeof matchMedia === 'function' ? matchMedia(NARROW_QUERY) : undefined;
	const [narrow, setNarrow] = createSignal(list?.matches ?? false);

	onSettled(() => {
		if (!list) {
			return;
		}

		function update() {
			setNarrow(list?.matches ?? false);
		}

		list.addEventListener('change', update);

		return () => list.removeEventListener('change', update);
	});

	return narrow;
}

/**
 * Shown instead of the playground on small screens.
 * @returns The notice.
 */
export function DesktopNotice() {
	return (
		<div class='pg-notice'>
			<img src={assets.logo} alt='' width='40' height='40' />
			<h1>Desktop only</h1>
			<p>The playground only works on desktop for now.</p>
			<Link to='/' data-variant='primary' data-size='sm'>
				Back to astral
			</Link>
		</div>
	);
}
