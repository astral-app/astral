import { Toast, ToastAction, ToastDescription, ToastRegion, ToastTitle } from '@ui-sdk/solid/toast';

export { toast } from '@ui-sdk/solid/toast';

/**
 * Mount once near the root; `toast()` from anywhere then shows here.
 * @returns The toast region.
 */
export function Toaster() {
	return (
		<ToastRegion side='bottom' align='center'>
			{() => (
				<Toast>
					<div data-name='toast-text'>
						<ToastTitle />
						<ToastDescription />
					</div>
					<ToastAction data-variant='primary' />
				</Toast>
			)}
		</ToastRegion>
	);
}
