import type * as PhoneDevice from './phone-device.gen';

export type Start = { root: string; version?: string; commit?: string; api?: string | null; device?: PhoneDevice.Device; discord_directory?: string; resource_directory?: string; secrets?: Record<string, string> };
