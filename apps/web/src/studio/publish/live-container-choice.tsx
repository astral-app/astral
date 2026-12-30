import { onSettled } from 'solid-js';

import { chooseLinkForm, linkForm, restoreLinkForm } from '~/addons/astral-link';
import { Button } from '~/ui';

/**
 * Switches the links and codes a dialog shows to the form LiveContainer opens, and back.
 * @returns The line.
 */
export function LiveContainerChoice() {
	const chosen = () => linkForm() === 'livecontainer';

	onSettled(restoreLinkForm);

	return (
		<div class='ws-dialog-actions'>
			<span class='ws-note'>
				{chosen()
					? 'For an iPhone that runs astral in LiveContainer.'
					: 'Does the iPhone run astral in LiveContainer?'}
			</span>
			<Button
				variant='ghost'
				size='sm'
				onClick={() => chooseLinkForm(chosen() ? 'astral' : 'livecontainer')}
			>
				{chosen() ? 'Use astral links' : 'Open in LiveContainer'}
			</Button>
		</div>
	);
}
