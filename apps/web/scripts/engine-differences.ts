import { join } from 'node:path';

import { writeEngineDifferences } from '../build/engine-differences';

const SITE = process.env.SITE || 'https://astral.llc';
const client = join(import.meta.dirname, '..', 'dist', 'client');

try {
	const sizes = Object.entries(await writeEngineDifferences(client, SITE));

	for (const [name, size] of sizes) {
		console.log(`From ${name}: ${size} bytes.`);
	}
} catch (error) {
	console.warn('Browsers will download the whole engine, because its differences failed:', error);
}
