import { Adb, AdbDaemonTransport, type AdbDaemonConnection } from '@yume-chan/adb';
import AdbWebCredentialStore from '@yume-chan/adb-credential-web';
import { AdbDaemonWebUsbDevice, AdbDaemonWebUsbDeviceManager } from '@yume-chan/adb-daemon-webusb';

import { UsbPhone } from './usb-phone';
import type { Wire } from './wire';

const KEY_NAME = 'astral studio';
const BUSY =
	'Another program on this computer holds the phone. Run adb kill-server, close Android Studio, then connect again.';

/**
 * Reaches a phone over an open adb connection.
 * @param serial The phone's serial number.
 * @param name The name to show.
 * @param connection The connection.
 * @returns The phone, once its owner allowed this computer.
 */
export async function phoneOver(
	serial: string,
	name: string,
	connection: AdbDaemonConnection,
): Promise<UsbPhone> {
	const adb = new Adb(
		await AdbDaemonTransport.authenticate({
			serial,
			connection,
			credentialStore: new AdbWebCredentialStore(KEY_NAME),
		}),
	);

	return new UsbPhone({
		name,
		dial: async (service) => (await adb.createSocket(service)) as unknown as Wire,
		gone: adb.disconnected,
		close: () => adb.close(),
	});
}

/**
 * Lets the person choose a phone on USB and connects to it. The phone asks its owner to allow this computer.
 * @returns The phone, or undefined when they chose none.
 */
export async function connectPhone(): Promise<UsbPhone | undefined> {
	const device = await AdbDaemonWebUsbDeviceManager.BROWSER?.requestDevice();

	if (!device) {
		return undefined;
	}

	try {
		return await phoneOver(device.serial, device.name, await device.connect());
	} catch (error) {
		throw error instanceof AdbDaemonWebUsbDevice.DeviceBusyError ? new Error(BUSY) : error;
	}
}
