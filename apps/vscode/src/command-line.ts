import { existsSync } from 'node:fs';
import { join } from 'node:path';

export const DEVICE_COMMANDS = new Set(['push', 'save', 'eval', 'errors']);

const REPOSITORY_RUNNER = [
	'whizzler',
	'run',
	'-q',
	'-p',
	'astral-tools',
	'--bin',
	'astral-dev',
	'--',
];

/**
 * Whether a folder is a checkout of the astral repository.
 * @param root The workspace folder.
 * @returns True when the core crate and the editor CLI are both present.
 */
export function insideAstralRepository(root: string): boolean {
	return (
		existsSync(join(root, 'crates', 'core', 'Cargo.toml')) &&
		existsSync(join(root, 'crates', 'tools', 'cli', 'editor.rs'))
	);
}

/**
 * The command that runs `astral-dev`: the configured one, the repository's Whizzler runner, or the installed binary.
 * @param configured The `astral.cli` setting.
 * @param root The workspace folder, if any.
 * @returns The program and its leading arguments.
 */
export function commandLine(configured: string, root: string | undefined): string[] {
	const trimmed = configured.trim();

	if (trimmed) {
		return trimmed.split(/\s+/);
	}

	if (root && insideAstralRepository(root)) {
		return REPOSITORY_RUNNER;
	}

	return ['astral-dev'];
}

export type DeviceError = { file: string; line: number; message: string };

/** A program and the arguments to run it with. */
export type Command = { program: string; args: string[] };

/**
 * Reads the errors a device command printed as JSON on its last line.
 * @param stdout The command's output.
 * @returns The well-formed errors; anything else is skipped.
 */
export function deviceErrors(stdout: string): DeviceError[] {
	const parsed: unknown = JSON.parse(stdout.trim().split('\n').at(-1) || '[]');

	return Array.isArray(parsed) ? parsed.filter(isDeviceError) : [];
}

function isDeviceError(value: unknown): value is DeviceError {
	if (
		typeof value !== 'object' ||
		value === null ||
		!('file' in value) ||
		!('line' in value) ||
		!('message' in value)
	) {
		return false;
	}

	return (
		typeof value.file === 'string' &&
		typeof value.line === 'number' &&
		typeof value.message === 'string'
	);
}

/**
 * An `astral-dev` subcommand, run the way `commandLine` picks.
 * @param configured The `astral.cli` setting.
 * @param root The workspace folder, if any.
 * @param name The subcommand.
 * @returns The program and its arguments.
 */
export function subcommand(configured: string, root: string | undefined, name: string): Command {
	const [program = 'astral-dev', ...prefix] = commandLine(configured, root);

	return { program, args: [...prefix, name] };
}

/**
 * The debug adapter's command, `astral-dev dap`.
 * @param configured The `astral.cli` setting.
 * @param root The workspace folder, if any.
 * @returns The program and its arguments.
 */
export function adapterCommand(configured: string, root: string | undefined): Command {
	return subcommand(configured, root, 'dap');
}

/**
 * The language server's command, `astral-dev lsp`.
 * @param configured The `astral.cli` setting.
 * @param root The workspace folder, if any.
 * @returns The program and its arguments.
 */
export function languageServerCommand(configured: string, root: string | undefined): Command {
	return subcommand(configured, root, 'lsp');
}

/**
 * Whether the bundled wasm language server runs instead of `astral-dev lsp`: no CLI is configured and the folder is not the astral repository.
 * @param configured The `astral.cli` setting.
 * @param root The workspace folder, if any.
 * @returns True when the bundled server should run.
 */
export function usesBundledServer(configured: string, root: string | undefined): boolean {
	return !configured.trim() && !(root && insideAstralRepository(root));
}

/**
 * The debug adapter's environment: the defined variables, plus `DEVICE` when one is picked.
 * @param environment The extension host's environment.
 * @param device The device to debug on, or empty for the default.
 * @returns The environment with undefined variables dropped.
 */
export function adapterEnvironment(
	environment: Record<string, string | undefined>,
	device: string,
): Record<string, string> {
	const defined = Object.entries(environment).filter(
		(entry): entry is [string, string] => entry[1] !== undefined,
	);

	return Object.fromEntries(device ? [...defined, ['DEVICE', device]] : defined);
}
