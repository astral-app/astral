import { parseToml, stringifyToml } from '~/studio/engine/tools';
import { slug, type ZipFile } from '~/studio/export';
import type { AddonFile } from '~/studio/workspace/addon-files';

import { DISCORD_SOUNDS } from '~/addons/discord-sounds';

import type { PackedFile } from './icon-pack';

export { DISCORD_SOUNDS };

export const SOUND_EXTENSIONS = ['mp3', 'm4a', 'wav', 'caf', 'aac'] as const;

const AUDIO_TYPES: Record<string, string> = {
	mp3: 'audio/mpeg',
	m4a: 'audio/mp4',
	wav: 'audio/wav',
	caf: 'audio/x-caf',
	aac: 'audio/aac',
};

export type SoundName = (typeof DISCORD_SOUNDS)[number]['sound'];
export type SoundFile = PackedFile & { extension: string };
export type SoundPack = {
	name: string;
	version: string;
	description: string;
	volume: number;
	sounds: Partial<Record<SoundName, SoundFile>>;
};

type SoundPackToml = Partial<Pick<SoundPack, 'name' | 'version' | 'description' | 'volume'>>;

/**
 * The MIME type a sound file plays as.
 * @param extension The file's extension.
 * @returns The type, or an empty string for a format astral doesn't play.
 */
export function audioType(extension: string): string {
	return AUDIO_TYPES[extension.toLowerCase()] ?? '';
}

/**
 * A sound file held in memory, playable through its object URL.
 * @param extension The file's extension.
 * @param bytes Its contents.
 * @returns The file.
 */
export function soundFile(extension: string, bytes: Uint8Array<ArrayBuffer>): SoundFile {
	const type = audioType(extension);

	return { url: URL.createObjectURL(new Blob([bytes], { type })), bytes, type, extension };
}

/**
 * A sound pack that replaces no sound.
 * @returns A fresh default pack.
 */
export function emptySoundPack(): SoundPack {
	return {
		name: 'My Sounds',
		version: '0.0.1',
		description: 'Made in the astral addon studio.',
		volume: 1,
		sounds: {},
	};
}

function isSoundName(name: string): name is SoundName {
	return DISCORD_SOUNDS.some((entry) => entry.sound === name);
}

/**
 * Reads a sound pack back from its manifest and sounds.
 * @param source The manifest.
 * @param files The sounds, by their path in the pack.
 * @returns The pack.
 */
export function soundPackFrom(source: string, files: AddonFile[]): SoundPack {
	const table = parseToml<SoundPackToml>(source);
	const pack = emptySoundPack();

	pack.name = table.name ?? pack.name;
	pack.version = table.version ?? pack.version;
	pack.description = table.description ?? pack.description;
	pack.volume = typeof table.volume === 'number' ? table.volume : pack.volume;

	for (const file of files) {
		const match = /^sounds\/([\w-]+)\.(\w+)$/.exec(file.name);

		if (match && isSoundName(match[1]) && audioType(match[2])) {
			pack.sounds[match[1]] = soundFile(match[2], file.bytes);
		}
	}

	return pack;
}

function soundPackManifest(pack: SoundPack): string {
	return stringifyToml({
		id: slug(pack.name, 'my-sounds'),
		name: pack.name,
		description: pack.description,
		version: pack.version,
		...(pack.volume === 1 ? {} : { volume: pack.volume }),
		authors: [{ name: 'you', id: '0' }],
	});
}

/**
 * The files of the sound pack's zip: its manifest and each replaced sound.
 * @param pack The sound pack.
 * @returns The zip entries.
 */
export function soundPackFiles(pack: SoundPack): ZipFile[] {
	const id = slug(pack.name, 'my-sounds');
	const sounds = DISCORD_SOUNDS.flatMap(({ sound }) => {
		const file = pack.sounds[sound];

		return file ? [{ name: `${id}/sounds/${sound}.${file.extension}`, bytes: file.bytes }] : [];
	});

	return [{ name: `${id}/manifest.toml`, text: soundPackManifest(pack) }, ...sounds];
}
