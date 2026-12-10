import { Link } from '@tanstack/solid-router';

import { assets } from './data';

/**
 * The astral logo and wordmark, linking home.
 * @returns The link.
 */
export function Brand() {
	return (
		<Link to='/' class='brand' aria-label='astral home'>
			<img src={assets.logo} alt='' width='30' height='30' />
			<span>astral</span>
		</Link>
	);
}
