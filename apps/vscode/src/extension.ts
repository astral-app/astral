import {
	LanguageClient,
	TransportKind,
	type CompletionItem,
	type ServerOptions,
} from 'vscode-languageclient/node';
import { spawn } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import * as vscode from 'vscode';

import {
	DEVICE_COMMANDS,
	adapterCommand,
	adapterEnvironment,
	commandLine,
	deviceErrors,
	languageServerCommand,
	usesBundledServer,
} from './command-line';
import {
	MAIN_FILE,
	PLUGIN_FILES,
	isText,
	pluginIn,
	possibleFolders,
	type Plugin,
} from './plugin-folder';
import { SOURCE_MESSAGE, simulatorHtml, studioLink } from './simulator-page';

const PUSH_DELAY_MS = 300;
const ERROR_CHECK_DELAY_MS = 1500;
const SIMULATOR_DELAY_MS = 400;

type Outcome = { code: number; stdout: string };

let output: vscode.LogOutputChannel;
let status: vscode.StatusBarItem;
let diagnostics: vscode.DiagnosticCollection;
let client: LanguageClient | undefined;
const pendingSaves = new Map<string, ReturnType<typeof setTimeout>>();
let simulator: vscode.WebviewPanel | undefined;
let shownFolder: string | undefined;
let simulatorTimer: ReturnType<typeof setTimeout> | undefined;

function settings() {
	return vscode.workspace.getConfiguration('astral');
}

function workspaceRoot(uri?: vscode.Uri) {
	const folder = uri
		? vscode.workspace.getWorkspaceFolder(uri)
		: vscode.workspace.workspaceFolders?.[0];

	return folder?.uri.fsPath;
}

function environmentFor(action: string) {
	const device = settings().get<string>('device', '');

	return device && DEVICE_COMMANDS.has(action) ? { ...process.env, DEVICE: device } : process.env;
}

function runEditor(
	action: string,
	file: string | undefined,
	root: string | undefined,
	extra: string[] = [],
): Promise<Outcome> {
	const [program, ...prefix] = commandLine(settings().get<string>('cli', ''), root);
	const argumentList = [...prefix, 'editor', action, ...(file ? [file] : []), ...extra];

	output.appendLine(`$ ${program} ${argumentList.join(' ')}`);

	return new Promise((resolve) => {
		let stdout = '';
		const child = spawn(program, argumentList, { cwd: root, env: environmentFor(action) });

		child.stdout.on('data', (data) => {
			stdout += data;
			output.append(data.toString());
		});
		child.stderr.on('data', (data) => output.append(data.toString()));
		child.on('error', (error) => {
			output.appendLine(`Failed to run ${program}: ${error.message}`);
			resolve({ code: 1, stdout });
		});
		child.on('close', (code) => resolve({ code: code ?? 1, stdout }));
	});
}

const SERVER_COMMANDS: Record<string, string> = {
	push: 'astral-dev.push',
	save: 'astral-dev.save',
	eval: 'astral-dev.eval',
	errors: 'astral-dev.deviceErrors',
};

function serverRuns(root: string | undefined) {
	return Boolean(client) && !usesBundledServer(settings().get<string>('cli', ''), root);
}

function asText(result: unknown) {
	if (result === null || result === undefined) return '';

	return typeof result === 'string' ? result : JSON.stringify(result);
}

async function runOnDevice(
	action: string,
	file: string,
	root: string | undefined,
	extra: string[] = [],
): Promise<Outcome> {
	const command = SERVER_COMMANDS[action];

	if (!command || !client || !serverRuns(root)) return runEditor(action, file, root, extra);

	try {
		const stdout = asText(
			await client.sendRequest('workspace/executeCommand', {
				command,
				arguments: [file, ...extra],
			}),
		);

		if (stdout) output.appendLine(stdout);

		return { code: 0, stdout };
	} catch (error) {
		output.appendLine(`Failed to run ${action} for ${file}: ${String(error)}`);

		return { code: 1, stdout: '' };
	}
}

function showResult(label: string, code: number) {
	status.text = code === 0 ? `$(check) astral: ${label}` : `$(error) astral: ${label} failed`;
	status.show();

	if (code !== 0) {
		output.show(true);
	}
}

function studioUrl() {
	return settings().get<string>('studioUrl', '') || 'https://astral.llc';
}

async function exists(uri: vscode.Uri) {
	return vscode.workspace.fs.stat(uri).then(
		() => true,
		() => false,
	);
}

async function pluginFolder(file: vscode.Uri): Promise<vscode.Uri | undefined> {
	for (const path of possibleFolders(file.path)) {
		const folder = file.with({ path });

		if (await exists(vscode.Uri.joinPath(folder, MAIN_FILE))) {
			return folder;
		}
	}

	return undefined;
}

async function contentOf(uri: vscode.Uri) {
	if (!isText(uri.path)) {
		return Buffer.from(await vscode.workspace.fs.readFile(uri)).toString('base64');
	}

	const open = vscode.workspace.textDocuments.find(
		(document) => document.uri.toString() === uri.toString(),
	);

	return open?.getText() ?? new TextDecoder().decode(await vscode.workspace.fs.readFile(uri));
}

async function readPlugin(folder: vscode.Uri): Promise<Plugin> {
	const uris = await vscode.workspace.findFiles(new vscode.RelativePattern(folder, PLUGIN_FILES));
	const files = await Promise.all(
		uris.map(
			async (uri) => [uri.path.slice(folder.path.length + 1), await contentOf(uri)] as const,
		),
	);

	return pluginIn(folder.path, new Map(files));
}

async function openFolder(): Promise<vscode.Uri | undefined> {
	const document = vscode.window.activeTextEditor?.document;
	const folder = document && (await pluginFolder(document.uri));

	if (!folder) {
		vscode.window.showWarningMessage('Open a file of a plugin first.');

		return undefined;
	}

	return folder;
}

async function openInStudio() {
	const folder = await openFolder();

	if (folder) {
		const plugin = await readPlugin(folder);
		const link = await studioLink('/studio', plugin, studioUrl());

		await vscode.env.openExternal(vscode.Uri.parse(link));
	}
}

function sendToSimulator(plugin: Plugin) {
	void simulator?.webview.postMessage({ kind: SOURCE_MESSAGE, ...plugin });
}

async function refreshSimulator(changed: vscode.Uri) {
	const folder = await pluginFolder(changed);

	if (folder && folder.path === shownFolder) {
		sendToSimulator(await readPlugin(folder));
	}
}

function refreshSimulatorSoon(changed: vscode.Uri) {
	if (!simulator || !shownFolder || !changed.path.startsWith(`${shownFolder}/`)) {
		return;
	}

	clearTimeout(simulatorTimer);
	simulatorTimer = setTimeout(() => {
		refreshSimulator(changed).catch((error: Error) =>
			output.appendLine(
				`Failed to refresh the simulator after ${changed.path}: ${error.message}`,
			),
		);
	}, SIMULATOR_DELAY_MS);
}

function watchPluginFiles(): vscode.FileSystemWatcher {
	const watcher = vscode.workspace.createFileSystemWatcher(PLUGIN_FILES);

	watcher.onDidCreate(refreshSimulatorSoon);
	watcher.onDidChange(refreshSimulatorSoon);
	watcher.onDidDelete(refreshSimulatorSoon);

	return watcher;
}

async function showSimulator() {
	const folder = await openFolder();

	if (!folder) {
		return;
	}

	const plugin = await readPlugin(folder);

	shownFolder = folder.path;

	if (simulator) {
		simulator.reveal(vscode.ViewColumn.Beside, true);
		sendToSimulator(plugin);

		return;
	}

	const link = await studioLink('/studio/phone', plugin, studioUrl());

	simulator = vscode.window.createWebviewPanel(
		'astral.simulator',
		'astral simulator',
		{ viewColumn: vscode.ViewColumn.Beside, preserveFocus: true },
		{ enableScripts: true, retainContextWhenHidden: true },
	);
	simulator.webview.html = simulatorHtml(link, randomBytes(16).toString('hex'));
	sendToSimulator(plugin);
	simulator.onDidDispose(() => {
		simulator = undefined;
		shownFolder = undefined;
	});
}

function fileCommand(action: string, label: string) {
	return async () => {
		const document = vscode.window.activeTextEditor?.document;

		if (!document) {
			vscode.window.showWarningMessage('Open a file inside an astral plugin folder first.');

			return;
		}

		const { code } = await runOnDevice(
			action,
			document.uri.fsPath,
			workspaceRoot(document.uri),
		);

		showResult(label, code);
	};
}

async function showDeviceErrors(file: string, root: string | undefined) {
	const { code, stdout } = await runOnDevice('errors', file, root);

	if (code !== 0) return;

	diagnostics.clear();
	const byFile = new Map<string, vscode.Diagnostic[]>();

	for (const error of deviceErrors(stdout)) {
		const line = Math.max(error.line - 1, 0);
		const diagnostic = new vscode.Diagnostic(
			new vscode.Range(line, 0, line, Number.MAX_SAFE_INTEGER),
			error.message,
			vscode.DiagnosticSeverity.Error,
		);

		diagnostic.source = 'astral device';
		byFile.set(error.file, [...(byFile.get(error.file) ?? []), diagnostic]);
	}

	for (const [path, list] of byFile) diagnostics.set(vscode.Uri.file(path), list);
}

async function runSelection() {
	const editor = vscode.window.activeTextEditor;

	if (!editor) return;

	const selected =
		editor.document.getText(editor.selection) ||
		editor.document.lineAt(editor.selection.active.line).text;
	const { code, stdout } = await runOnDevice(
		'eval',
		editor.document.uri.fsPath,
		workspaceRoot(editor.document.uri),
		[selected],
	);
	const result = stdout.trim().split('\n').at(-1) ?? '';

	if (code === 0) {
		vscode.window.showInformationMessage(
			result ? `astral: ${result}` : 'astral: ran on the device',
		);
	} else {
		showResult('run', code);
	}
}

async function pushSaved(document: vscode.TextDocument, file: string) {
	pendingSaves.delete(file);
	const root = workspaceRoot(document.uri);
	const { code, stdout } = await runOnDevice('save', file, root);

	if (code !== 0 || stdout.trim()) {
		showResult('pushed', code);
	}

	if (code === 0 && stdout.trim()) {
		setTimeout(() => void showDeviceErrors(file, root), ERROR_CHECK_DELAY_MS);
	}
}

function scheduleSave(document: vscode.TextDocument) {
	if (!settings().get<boolean>('pushOnSave', true)) return;

	const file = document.uri.fsPath;

	clearTimeout(pendingSaves.get(file));
	pendingSaves.set(
		file,
		setTimeout(() => void pushSaved(document, file), PUSH_DELAY_MS),
	);
}

function serverOptions(context: vscode.ExtensionContext, root: string | undefined): ServerOptions {
	const configured = settings().get<string>('cli', '');

	if (usesBundledServer(configured, root)) {
		output.appendLine('$ bundled astral-lsp.wasm');

		return {
			module: context.asAbsolutePath('dist/wasm-server.js'),
			transport: TransportKind.stdio,
			options: { cwd: root, execArgv: ['--no-warnings'] },
		};
	}

	const { program, args } = languageServerCommand(configured, root);

	output.appendLine(`$ ${program} ${args.join(' ')}`);

	return { command: program, args, options: { cwd: root, env: environmentFor('push') } };
}

async function startLanguageServer(context: vscode.ExtensionContext) {
	client = new LanguageClient('astral', 'astral', serverOptions(context, workspaceRoot()), {
		documentSelector: [{ scheme: 'file', language: 'lua' }],
		outputChannel: output,
		initializationOptions: { renamesNewNames: true },
	});
	await client.start();
}

async function renameAt(uri: string, place: { line: number; character: number }) {
	const editor = await vscode.window.showTextDocument(vscode.Uri.parse(uri));
	const position = new vscode.Position(place.line, place.character);

	editor.selection = new vscode.Selection(position, position);
	await vscode.commands.executeCommand('editor.action.rename');
}

async function manifestCompletions(
	document: vscode.TextDocument,
	position: vscode.Position,
): Promise<vscode.CompletionItem[]> {
	if (!client?.isRunning()) {
		return [];
	}

	const items = await client.sendRequest<CompletionItem[]>('astral/manifestCompletion', {
		text: document.getText(),
		position: client.code2ProtocolConverter.asPosition(position),
	});

	return items.map((item) => client!.protocol2CodeConverter.asCompletionItem(item));
}

async function restartLanguageServer(context: vscode.ExtensionContext) {
	await client?.stop();
	await startLanguageServer(context);
}

function createDebugAdapter(session: vscode.DebugSession): vscode.DebugAdapterDescriptor {
	const root = session.workspaceFolder?.uri.fsPath ?? workspaceRoot();
	const { program, args } = adapterCommand(settings().get<string>('cli', ''), root);

	return new vscode.DebugAdapterExecutable(program, args, {
		cwd: root,
		env: adapterEnvironment(process.env, settings().get<string>('device', '')),
	});
}

/**
 *
 */
export function activate(context: vscode.ExtensionContext) {
	output = vscode.window.createOutputChannel('astral', { log: true });
	status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left);
	status.command = 'workbench.action.output.toggleOutput';
	diagnostics = vscode.languages.createDiagnosticCollection('astral');
	context.subscriptions.push(
		output,
		status,
		diagnostics,
		vscode.languages.registerCompletionItemProvider(
			{ scheme: 'file', pattern: '**/manifest.toml' },
			{ provideCompletionItems: manifestCompletions },
			'"',
		),
		vscode.commands.registerCommand('astral.renameAt', renameAt),
		vscode.commands.registerCommand('astral.runSelection', runSelection),
		vscode.commands.registerCommand('astral.push', fileCommand('push', 'pushed')),
		vscode.commands.registerCommand('astral.test', fileCommand('test', 'tests passed')),
		vscode.commands.registerCommand('astral.lint', fileCommand('lint', 'lint clean')),
		vscode.commands.registerCommand('astral.openInStudio', openInStudio),
		vscode.commands.registerCommand('astral.showSimulator', showSimulator),
		watchPluginFiles(),
		vscode.workspace.onDidChangeTextDocument(({ document }) =>
			refreshSimulatorSoon(document.uri),
		),
		vscode.commands.registerCommand('astral.restartLanguageServer', () =>
			restartLanguageServer(context),
		),
		vscode.debug.registerDebugAdapterDescriptorFactory('astral', {
			createDebugAdapterDescriptor: createDebugAdapter,
		}),
		vscode.workspace.onDidSaveTextDocument(scheduleSave),
	);
	startLanguageServer(context);
}

/**
 * Cancels pending saves and stops the language server.
 * @returns A promise that settles once the server stops, or undefined when none runs.
 */
export function deactivate() {
	for (const timer of pendingSaves.values()) clearTimeout(timer);
	clearTimeout(simulatorTimer);

	return client?.stop();
}
