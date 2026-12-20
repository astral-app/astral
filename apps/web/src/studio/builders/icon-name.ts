const SIZE_SUFFIX = /(?:@\dx|~ipad|[-_]\d+(?:dp|px)|[-_](?:x{0,3}h|m|l)dpi)$/;
const COPY_SUFFIX = /(?:\s*\(\d+\)|\s+copy(?:\s+\d+)?)$/;

function bareName(fileName: string): string {
	let name = fileName
		.split(/[\\/]/)
		.at(-1)!
		.replace(/\.png$/i, '')
		.replace(COPY_SUFFIX, '')
		.toLowerCase();

	while (SIZE_SUFFIX.test(name)) {
		name = name.replace(SIZE_SUFFIX, '');
	}

	return name.replace(/[\s-]+/g, '_');
}

/**
 * The Discord icon a dropped PNG replaces, matched loosely against the known names.
 * @param fileName A name like ic_mana_bell@3x.png, bell.png or IC_MANA_BELL_24dp (1).png.
 * @param known Discord's icon names.
 * @returns The matching icon name, or the cleaned file name when none matches.
 */
export function matchIconName(fileName: string, known: ReadonlySet<string>): string {
	const name = bareName(fileName);
	const unprefixed = name.replace(/^ic_(?:mana_)?/, '');

	return (
		[name, `ic_mana_${unprefixed}`, `ic_${unprefixed}`].find((candidate) =>
			known.has(candidate),
		) ?? name
	);
}
