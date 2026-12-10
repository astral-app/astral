import { LanguageClient } from 'vscode-languageclient/node';
import { spawn } from 'node:child_process';
import * as vscode from 'vscode';

import {
	DEVICE_COMMANDS,
	adapterCommand,
	adapterEnvironment,
	commandLine,
	deviceErrors,
	languageServerCommand,
} from './command-line';

const PUSH_DELAY_MS = 300;
const ERROR_CHECK_DELAY_MS = 1500;

type Outcome = { code: number; stdout: string };

let output: vscode.OutputChannel;
let status: vscode.StatusBarItem;
let diagnostics: vscode.DiagnosticCollection;
let client: LanguageClient | undefined;
const pendingSaves = new Map<string, ReturnType<typeof setTimeout>>();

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

function showResult(label: string, code: number) {
	status.text = code === 0 ? `$(check) astral: ${label}` : `$(error) astral: ${label} failed`;
	status.show();

	if (code !== 0) {
		output.show(true);
	}
}

function fileCommand(action: string, label: string) {
	return async () => {
		const document = vscode.window.activeTextEditor?.document;

		if (!document) {
			vscode.window.showWarningMessage('Open a file inside an astral plugin folder first.');

			return;
		}

		const { code } = await runEditor(action, document.uri.fsPath, workspaceRoot(document.uri));

		showResult(label, code);
	};
}

async function showDeviceErrors(file: string, root: string | undefined) {
	const { code, stdout } = await runEditor('errors', file, root);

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
	const { code, stdout } = await runEditor(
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
	const { code, stdout } = await runEditor('save', file, root);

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

async function startLanguageServer() {
	const root = workspaceRoot();
	const { program, args } = languageServerCommand(settings().get<string>('cli', ''), root);

	output.appendLine(`$ ${program} ${args.join(' ')}`);
	client = new LanguageClient(
		'astral',
		'astral',
		{ command: program, args, options: { cwd: root } },
		{ documentSelector: [{ scheme: 'file', language: 'lua' }], outputChannel: output },
	);
	await client.start();
}

async function restartLanguageServer() {
	await client?.stop();
	await startLanguageServer();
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
	output = vscode.window.createOutputChannel('astral');
	status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left);
	status.command = 'workbench.action.output.toggleOutput';
	diagnostics = vscode.languages.createDiagnosticCollection('astral');
	context.subscriptions.push(
		output,
		status,
		diagnostics,
		vscode.commands.registerCommand('astral.runSelection', runSelection),
		vscode.commands.registerCommand('astral.push', fileCommand('push', 'pushed')),
		vscode.commands.registerCommand('astral.test', fileCommand('test', 'tests passed')),
		vscode.commands.registerCommand('astral.lint', fileCommand('lint', 'lint clean')),
		vscode.commands.registerCommand('astral.restartLanguageServer', restartLanguageServer),
		vscode.debug.registerDebugAdapterDescriptorFactory('astral', {
			createDebugAdapterDescriptor: createDebugAdapter,
		}),
		vscode.workspace.onDidSaveTextDocument(scheduleSave),
	);
	startLanguageServer();
}

/**
 * Cancels pending saves and stops the language server.
 * @returns A promise that settles once the server stops, or undefined when none runs.
 */
export function deactivate() {
	for (const timer of pendingSaves.values()) clearTimeout(timer);

	return client?.stop();
}
