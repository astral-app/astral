import '~/playground/phone.css';

import { Show } from 'solid-js';

import { iconSource, stockIcon } from './icons';
import { css, type Color } from './css-color';

export type IconProps = { name?: string; size?: number; color?: Color };

/**
 * Draws a Discord icon: the icon pack's image when it has one, else the stock shape, else a placeholder glyph.
 * @param props The icon name, size in pixels and tint.
 * @returns The image or glyph.
 */
export function Icon(props: IconProps) {
	const value = () => String(props.name ?? '');
	const size = () => `${props.size ?? 18}px`;

	return (
		<Show
			when={iconSource(value())}
			fallback={
				<span
					class={stockIcon(value()) ? 'icon-stock' : 'icon-glyph'}
					title={value().replace(/^res:\/\//, '')}
					style={{
						width: size(),
						height: size(),
						color: css(props.color, 'currentColor'),
						'--icon': stockIcon(value()) ? `url("${stockIcon(value())}")` : undefined,
					}}
				/>
			}
		>
			{(source) => (
				<img
					class='icon-image'
					src={source()}
					alt=''
					style={{ width: size(), height: size() }}
				/>
			)}
		</Show>
	);
}
