import type { SimulatedPhone } from '~/studio/engine/phone';
import type { PhoneControl } from '~/studio/phone-control';

/**
 * Waits while a phone goes on by itself.
 * @param length How long, in milliseconds.
 * @returns When it is over.
 */
export function pause(length: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, length));
}

/**
 * Tries something on a second phone like the open one and turns it off again.
 * @param control The open phone.
 * @param work What to do on the second one.
 * @param unlike What to choose differently on it, such as its language.
 * @returns What the work found.
 */
export async function onSparePhone<T>(
	control: PhoneControl,
	work: (phone: SimulatedPhone, plugin: string) => Promise<T>,
	unlike: Parameters<PhoneControl['spare']>[0] = [],
): Promise<T> {
	const { phone, plugin } = await control.spare(unlike);

	try {
		return await work(phone, plugin);
	} finally {
		phone.stop();
	}
}
