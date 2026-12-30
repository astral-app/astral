import { Show, createSignal, onSettled } from 'solid-js';

import { type LinkForm, chooseLinkForm, linkForm, restoreLinkForm } from './astral-link';
import { isApplePhone } from './install-link';

type FormButtonProps = { form: LinkForm; label: string };

const CHOSEN: Record<Exclude<LinkForm, 'astral'>, string> = {
	discord: 'Install opens Discord directly, for jailbroken iPhones.',
	livecontainer: 'Install opens astral in LiveContainer.',
};

function FormButton(props: FormButtonProps) {
	return (
		<button type='button' onClick={() => chooseLinkForm(props.form)}>
			{props.label}
		</button>
	);
}

/**
 * On an iPhone, lets people whose Discord is jailbroken or runs in LiveContainer switch the Install buttons to a link their phone can open.
 * @returns The line, or nothing on other devices.
 */
export function LinkFormChoice() {
	const [shown, setShown] = createSignal(false);

	function chosen() {
		const form = linkForm();

		return form === 'astral' ? undefined : CHOSEN[form];
	}

	onSettled(() => {
		restoreLinkForm();
		setShown(isApplePhone(navigator));
	});

	return (
		<Show when={shown()}>
			<p class='addon-link-form'>
				<Show
					when={chosen()}
					fallback={
						<>
							Install does nothing?{' '}
							<FormButton form='livecontainer' label='Open in LiveContainer' /> or, on
							a jailbroken iPhone,{' '}
							<FormButton form='discord' label='open Discord directly' />
						</>
					}
				>
					{(text) => (
						<>
							{text()} <FormButton form='astral' label='Use astral links' />
						</>
					)}
				</Show>
			</p>
		</Show>
	);
}
