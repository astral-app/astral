import { omit, onSettled } from 'solid-js';
import type { JSX } from '@solidjs/web';

/**
 * A capsule of links where one pill marks the current link and slides to the next one picked; hover only brightens text.
 * Links mark themselves current with `aria-current` (TanStack's `activeProps`); the pill follows that attribute,
 * so route changes move it too. Before hydration the current link draws its own pill.
 */
export function SlidingNav(props: JSX.HTMLAttributes<HTMLElement>) {
	const rest = omit(props, 'children');
	let nav!: HTMLElement;
	let pill!: HTMLSpanElement;

	onSettled(() => {
		function place(animate: boolean, picked?: HTMLElement): void {
			const item = picked ?? nav.querySelector<HTMLElement>('[aria-current]');

			pill.toggleAttribute('data-visible', item !== null);

			if (!item) return;

			pill.toggleAttribute('data-instant', !animate);
			pill.style.setProperty('--pill-x', `${item.offsetLeft}px`);
			pill.style.setProperty('--pill-y', `${item.offsetTop}px`);
			pill.style.setProperty('--pill-w', `${item.offsetWidth}px`);
			pill.style.setProperty('--pill-h', `${item.offsetHeight}px`);
		}

		place(false);
		nav.toggleAttribute('data-ready', true);
		const current = new MutationObserver(() => place(true));

		current.observe(nav, { subtree: true, attributeFilter: ['aria-current'] });
		const size = new ResizeObserver(() => place(false));

		size.observe(nav);
		// Slide on the click itself, not once the next route has loaded and the link turns current.
		function pick(event: MouseEvent): void {
			const link = (event.target as Element).closest<HTMLElement>('a');
			const plain =
				event.button === 0 &&
				!event.metaKey &&
				!event.ctrlKey &&
				!event.shiftKey &&
				!event.altKey;

			if (link && plain && nav.contains(link)) {
				place(true, link);
			}
		}

		nav.addEventListener('click', pick);

		return () => {
			current.disconnect();
			size.disconnect();
			nav.removeEventListener('click', pick);
		};
	});

	return (
		<nav {...rest} ref={nav}>
			<span class='nav-pill' ref={pill} aria-hidden='true' />
			{props.children}
		</nav>
	);
}
