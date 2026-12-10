import { Link } from '@tanstack/solid-router';
import type { JSX } from '@solidjs/web';

import { HomeIcon, SparkleIcon } from '~/ui/icons';

export type EmptyStateProps = {
	icon: JSX.Element;
	title: string;
	heading?: 'h1' | 'h3';
	children: JSX.Element;
	actions?: JSX.Element;
};

/**
 * A washed card with an accent icon, a title, a line of help and optional actions.
 * @returns The empty state.
 */
export function EmptyState(props: EmptyStateProps) {
	return (
		<div class='empty-state'>
			{props.icon}
			{props.heading === 'h1' ? <h1>{props.title}</h1> : <h3>{props.title}</h3>}
			<p>{props.children}</p>
			{props.actions && <div class='empty-state-actions'>{props.actions}</div>}
		</div>
	);
}

/**
 * The site-wide 404, shown inside the normal header and footer.
 * @returns The not-found page.
 */
export function NotFound() {
	return (
		<div class='wrap not-found'>
			<EmptyState
				icon={<SparkleIcon />}
				heading='h1'
				title='Lost in space'
				actions={
					<>
						<Link to='/' data-variant='primary'>
							<HomeIcon />
							<span>Go home</span>
						</Link>
						<Link to='/addons/plugins' data-variant='secondary'>
							Browse addons
						</Link>
					</>
				}
			>
				This page doesn't exist, or it has moved.
			</EmptyState>
		</div>
	);
}
