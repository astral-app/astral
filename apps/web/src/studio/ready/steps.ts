import { flashProblem } from '~/studio/builders/flash-check';
import { shaderRefusal } from '~/studio/builders/phone-shader';
import { checkFile } from '~/studio/engine/checker';
import { bundleProblems, manifestProblems, parseToml } from '~/studio/engine/tools';
import { AcceptedFindings } from '~/studio/judge/accepted';
import { CHECKS } from '~/studio/judge/checks';
import { lineOfByte } from '~/studio/judge/source-place';
import { onSparePhone } from '~/studio/judge/spare-phone';
import type { Check } from '~/studio/judge/verdict';
import type { CrawlReport, CrawledScreen } from '~/studio/phone-control';
import type { PhonePlatform, Session } from '~/studio/session';
import type { Studio } from '~/studio/studio';
import { hunt, type HuntReport } from '~/studio/testing/hunt';
import { runTests } from '~/studio/testing/run-tests';
import { phoneTestFiles, ruleFiles, testFiles } from '~/studio/testing/test-files';
import { addonId, folderName, textIn } from '~/studio/workspace/addon-files';
import { MAIN_FILE, shippedFiles, type PluginFiles } from '~/studio/workspace/plugin-files';
import { STUDIO_AUTHOR } from '~/studio/workspace/plugin-details';
import type { Workspace } from '~/studio/workspace/workspace';

import type { Finding, ReadyStep } from './ready';

export type ReadyHost = { session: Session; studio: Studio; workspace: Workspace };

const HUNT_MS = 20_000;
const HUNT_SEED = 1;
const TRANSLATION = /^i18n\/([\w-]+)\.toml$/;
const ENGLISH = 'i18n/en-US.toml';
const CRAWLS: { platform: PhonePlatform; locale: string; name: string }[] = [
	{ platform: 'ios', locale: 'en-US', name: 'Every screen on iOS' },
	{ platform: 'android', locale: 'en-US', name: 'Every screen on Android' },
	{ platform: 'ios', locale: 'ar', name: 'Every screen in Arabic' },
	{ platform: 'android', locale: 'de', name: 'Every screen in German' },
];

function counted(count: number, one: string, more: string): string {
	return `${count} ${count === 1 ? one : more}`;
}

/** What the catalog's own checks say about the folder the addon is published as. */
async function detailsFindings({ studio, workspace }: ReadyHost): Promise<Finding[]> {
	const { mode } = studio;
	const own = mode === 'plugin' ? textIn(workspace.details.id) : '';
	const id = own || addonId(mode, workspace.title);
	const { id: builtId, main, files } = workspace.built({ id });
	const manifestName = main === MAIN_FILE ? 'manifest.toml' : main;
	const manifest = files.find(({ name }) => name === manifestName)?.text ?? '';
	const place = mode === 'theme' ? builtId : folderName(id, workspace.title);
	const problems = [
		...manifestProblems(mode, place, manifest),
		...(mode === 'bundle' ? bundleProblems(id, files) : []),
	];
	const shown = [...new Set(problems)].map((title) => ({ about: title, title }));

	return workspace.authors.includes(STUDIO_AUTHOR)
		? [
				...shown,
				{
					about: 'author',
					title: 'Nobody is credited as its author',
					detail: 'Sign in to astral in the sidebar, or add an author under Details.',
				},
			]
		: shown;
}

async function shaderFindings({ workspace }: ReadyHost): Promise<Finding[]> {
	const { files } = workspace.built();
	const refusal = (await shaderRefusal(files)) ?? (await flashProblem(files));

	return refusal ? [{ about: 'shader', title: refusal }] : [];
}

async function codeFindings({ session }: ReadyHost): Promise<Finding[]> {
	const known = session.knownApi;
	const files = { ...session.files };
	const code = Object.entries({
		[MAIN_FILE]: session.source,
		...shippedFiles(files),
	}).filter(([path]) => path.endsWith('.lua'));
	const findings: Finding[] = [];

	for (const [path, text] of code) {
		const { problems } = await checkFile(text, known, null, files);

		for (const { line, severity, message } of problems) {
			findings.push({
				about: `${path} ${message}`,
				title: `${path}:${line} ${message}`,
				soft: severity !== 'error',
				path,
				line,
			});
		}
	}

	return findings;
}

/**
 * Finds texts that some of an addon's languages lack.
 * @param files The addon's files.
 * @returns A finding for each language with gaps.
 */
export function languageFindings(files: PluginFiles): Finding[] {
	const languages = Object.keys(files).filter((path) => TRANSLATION.test(path));

	if (languages.length === 0) {
		return [];
	}

	if (!languages.includes(ENGLISH)) {
		return [
			{
				about: 'english',
				title: `There is no ${ENGLISH}`,
				detail: 'People whose language is missing get English.',
			},
		];
	}

	const english = Object.keys(parseToml(files[ENGLISH] ?? ''));

	return languages
		.filter((path) => path !== ENGLISH)
		.flatMap((path): Finding[] => {
			const own = new Set(Object.keys(parseToml(files[path] ?? '')));
			const missing = english.filter((key) => !own.has(key));
			const unknown = [...own].filter((key) => !english.includes(key));
			const gaps: Finding[] = [];

			if (missing.length > 0) {
				gaps.push({
					about: `${path} missing`,
					title: `${path} lacks ${counted(missing.length, 'text', 'texts')}`,
					detail: `They show in English: ${missing.join(', ')}`,
					soft: true,
					path,
				});
			}

			if (unknown.length > 0) {
				gaps.push({
					about: `${path} unknown`,
					title: `${path} has ${counted(unknown.length, 'text', 'texts')} that English lacks`,
					detail: unknown.join(', '),
					path,
				});
			}

			return gaps;
		});
}

/**
 * Says what was wrong with the screens of one phone.
 * @param screens The screens it opened.
 * @param source The addon's main.lua, to name lines.
 * @returns The findings.
 */
export function screenFindings(screens: CrawledScreen[], source: string): Finding[] {
	return screens.flatMap(({ route, opened, errors, contrast, scrambled }): Finding[] => [
		...(opened ? [] : [{ about: `${route} closed`, title: `${route} did not open` }]),
		...errors.map((error) => ({
			about: `${route} ${error}`,
			title: `An error on ${route}`,
			detail: error,
		})),
		...contrast.map(({ text, foreground, background, ratio, needed }) => ({
			about: `faint ${text} ${foreground} ${background}`,
			title: `“${text}” is hard to read on ${route}`,
			detail: `${foreground} on ${background} is ${ratio}:1 and needs ${needed}:1`,
		})),
		...scrambled.map(({ text, offset }) => ({
			about: `scrambled ${text}`,
			title: `“${text}” changes its order when the name runs from right to left`,
			detail: 'Wrap the name with astral.text.isolate(name).',
			line: offset === null ? undefined : lineOfByte(source, offset),
		})),
	]);
}

function crawlStep({ session }: ReadyHost, crawl: (typeof CRAWLS)[number]): ReadyStep {
	return {
		id: `screens ${crawl.platform} ${crawl.locale}`,
		name: crawl.name,
		tab: 'tests',
		run: () =>
			onSparePhone(
				session.control,
				async (phone) => {
					const report = (await phone.tool('phone_crawl', {
						now: Date.now(),
					})) as CrawlReport;

					return screenFindings(report.screens, session.source);
				},
				[
					{ set: 'platform', platform: crawl.platform },
					{ set: 'locale', locale: crawl.locale },
				],
			),
	};
}

async function testFindings({ session }: ReadyHost): Promise<Finding[]> {
	const files = { ...session.files, [MAIN_FILE]: session.source };

	if (testFiles(files).length === 0) {
		return phoneTestFiles(files).length > 0
			? []
			: [
					{
						about: 'no tests',
						title: 'It has no tests',
						detail: 'A test tells you when a change breaks it.',
						soft: true,
					},
				];
	}

	const results = await runTests(files);

	return results
		.filter(({ ok }) => !ok)
		.map(({ file, platform, error }) => ({
			about: `${file} ${platform}`,
			title: `${file} fails on ${platform === 'ios' ? 'iOS' : 'Android'}`,
			detail: error,
			path: file,
		}));
}

function phoneTestProblem(session: Session, file: string): Promise<Finding | undefined> {
	return new Promise((resolve, reject) => {
		session.control
			.testOnPhone(file, session.files[file] ?? '', ({ progress }) => {
				if (progress.state === 'passed') {
					resolve(undefined);
				} else if (progress.state === 'failed') {
					resolve({
						about: file,
						title: `${file} fails on the phone`,
						detail: progress.message,
						path: file,
						line: progress.line || undefined,
					});
				}
			})
			.catch(reject);
	});
}

async function phoneTestFindings({ session }: ReadyHost): Promise<Finding[]> {
	const findings: Finding[] = [];

	for (const file of phoneTestFiles({ ...session.files })) {
		const problem = await phoneTestProblem(session, file);

		if (problem) {
			findings.push(problem);
		}
	}

	return findings;
}

function huntFindings({ session }: ReadyHost, isStopped: () => boolean): Promise<Finding[]> {
	return onSparePhone(session.control, async (phone, plugin) => {
		const ends = performance.now() + HUNT_MS;
		let last: HuntReport | undefined;

		await hunt(
			phone,
			plugin,
			HUNT_SEED,
			(report) => {
				last = report;

				return !isStopped() && performance.now() < ends;
			},
			{ tests: ruleFiles({ ...session.files }) },
		);

		return (last?.crashes ?? []).map(({ failure, attempt }) => ({
			about: `crash ${failure.message}`,
			title: failure.message.split('\n')[0] ?? 'It failed',
			detail: 'The bug finder made this happen.',
			line: failure.chunk === plugin ? (failure.line ?? undefined) : undefined,
			replay: attempt.deeds,
		}));
	});
}

function judgeStep({ session }: ReadyHost, accepted: AcceptedFindings, check: Check): ReadyStep {
	return {
		id: check.id,
		name: check.name,
		tab: 'tests',
		run: async () => {
			const { verdicts } = await check.run(session, check.amount?.usual);

			return verdicts.map(({ about, title, detail, soft, line, replay }) => ({
				about: `${check.id} ${about}`,
				title,
				detail,
				soft: soft || accepted.has(session.control.addonId, `${check.id} ${about}`),
				line,
				replay,
			}));
		},
	};
}

/**
 * Everything to look at before the open addon is published.
 * @param host The session, the studio and the workspace.
 * @returns The checks, the quick ones first.
 */
export function readySteps(host: ReadyHost): ReadyStep[] {
	const { session, studio } = host;
	const details: ReadyStep = {
		id: 'details',
		name: 'Its details',
		run: () => detailsFindings(host),
	};

	if (studio.mode !== 'plugin') {
		return studio.mode === 'shader' || studio.mode === 'bundle'
			? [details, { id: 'shader', name: 'Its shader', run: () => shaderFindings(host) }]
			: [details];
	}

	const accepted = new AcceptedFindings();

	return [
		details,
		{ id: 'code', name: 'Its code', tab: 'problems', run: () => codeFindings(host) },
		{
			id: 'languages',
			name: 'Its languages',
			run: async () => languageFindings({ ...session.files }),
		},
		{ id: 'tests', name: 'Its tests', tab: 'tests', run: () => testFindings(host) },
		...(phoneTestFiles({ ...session.files }).length > 0
			? [
					{
						id: 'phone tests',
						name: 'Its tests on the phone',
						tab: 'tests' as const,
						run: () => phoneTestFindings(host),
					},
				]
			: []),
		...CRAWLS.map((crawl) => crawlStep(host, crawl)),
		...CHECKS.map((check) => judgeStep(host, accepted, check)),
		{
			id: 'bugs',
			name: 'Twenty seconds of looking for bugs',
			tab: 'tests',
			run: (isStopped) => huntFindings(host, isStopped),
		},
	];
}
