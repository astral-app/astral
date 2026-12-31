type Environment = Record<string, string | undefined>;

/**
 * How to start the astral CLI: a built one named by `ASTRAL_CLI`, otherwise through Whizzler.
 * @param environment The variables to read.
 * @returns The program and its first arguments. Throws in CI without `ASTRAL_CLI`, where compiling it would take minutes.
 */
export function astralCommand(
	{ ASTRAL_CLI, CI }: Environment = process.env,
): [string, ...string[]] {
	if (ASTRAL_CLI) {
		return [ASTRAL_CLI];
	}

	if (CI) {
		throw new Error(
			'Set ASTRAL_CLI to the astral CLI this job already has, so it is not compiled again.',
		);
	}

	return ['whizzler', 'astral'];
}
