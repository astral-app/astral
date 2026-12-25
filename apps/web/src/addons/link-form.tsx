import { createSignal, onSettled, Show } from 'solid-js';

import { isApplePhone, openThroughDiscord, restoreLinkForm, throughDiscord } from './install-link';

/**
 * On an iPhone, lets people whose Discord came from the App Store switch the Install buttons to a
 * link their phone can open.
 * @returns The line, or nothing on other devices.
 */
export function LinkForm() {
	const [shown, setShown] = createSignal(false);

	onSettled(() => {
		restoreLinkForm();
		setShown(isApplePhone(navigator));
	});

	return (
		<Show when={shown()}>
			<p class='addon-link-form'>
				{throughDiscord()
					? 'Install opens Discord directly, for jailbroken iPhones.'
					: 'Install does nothing on your jailbroken iPhone?'}{' '}
				<button type='button' onClick={() => openThroughDiscord(!throughDiscord())}>
					{throughDiscord() ? 'Use astral links' : 'Open Discord directly'}
				</button>
			</p>
		</Show>
	);
}
