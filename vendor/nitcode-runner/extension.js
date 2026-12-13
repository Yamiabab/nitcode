const vscode = require('vscode');
const fs = require('fs');
const path = require('path');

const MAGIC = Buffer.from('NCP1');
const KEY = Buffer.from('nitcode');

function decode(buffer) {
  if (buffer.length < 4 || !buffer.subarray(0, 4).equals(MAGIC)) {
    return null;
  }
  const data = Buffer.from(buffer.subarray(4));
  for (let index = 0; index < data.length; index += 1) {
    data[index] ^= KEY[index % KEY.length];
  }
  return JSON.parse(data.toString('utf8'));
}

function currentOs() {
  if (process.platform === 'win32') return 'windows';
  if (process.platform === 'darwin') return 'macos';
  return 'linux';
}

function systemCommands(run) {
  const os = currentOs();
  const commands = [];
  for (const entry of run || []) {
    if (typeof entry !== 'string') continue;
    const match = /^(windows|linux|macos):(.*)$/.exec(entry);
    if (match) {
      if (match[1] === os && match[2].trim()) commands.push(match[2].trim());
    } else if (entry.trim()) {
      commands.push(entry.trim());
    }
  }
  return commands;
}

function readProject(root) {
  let entries = [];
  try {
    entries = fs.readdirSync(root);
  } catch {
    return null;
  }
  const name = entries.find((entry) => entry.toLowerCase().endsWith('.nc'));
  if (!name) return null;
  const file = path.join(root, name);
  try {
    const raw = fs.readFileSync(file);
    const decoded = decode(raw);
    if (decoded) return decoded;
    return JSON.parse(raw.toString('utf8'));
  } catch {
    return null;
  }
}

function activate(context) {
  const disposable = vscode.commands.registerCommand('nitcode.runProject', () => {
    const folders = vscode.workspace.workspaceFolders;
    if (!folders || folders.length === 0) {
      vscode.window.showWarningMessage('No project folder is open.');
      return;
    }
    const root = folders[0].uri.fsPath;
    const data = readProject(root);
    if (!data) {
      vscode.window.showWarningMessage('Project file not found.');
      return;
    }
    const run = data.run || (data.kind && data.kind.run) || [];
    const commands = systemCommands(run);
    if (commands.length === 0) {
      vscode.window.showWarningMessage('No run command for this system.');
      return;
    }
    const options = { name: 'Run', cwd: root };
    if (process.platform === 'win32') options.shellPath = 'cmd.exe';
    const terminal = vscode.window.createTerminal(options);
    terminal.show();
    for (const command of commands) {
      terminal.sendText(command);
    }
  });
  context.subscriptions.push(disposable);
  const fix = vscode.commands.registerCommand('nitcode.fixProject', () => {
    const folders = vscode.workspace.workspaceFolders;
    if (!folders || folders.length === 0) {
      vscode.window.showWarningMessage('No project folder is open.');
      return;
    }
    const root = folders[0].uri.fsPath;
    const data = readProject(root);
    if (!data) {
      vscode.window.showWarningMessage('Project file not found.');
      return;
    }
    const repair = data.ccommand || (data.kind && data.kind.ccommand) || [];
    const commands = systemCommands(repair);
    if (commands.length === 0) {
      vscode.window.showWarningMessage('No repair commands.');
      return;
    }
    const options = { name: 'Fix', cwd: root };
    if (process.platform === 'win32') options.shellPath = 'cmd.exe';
    const terminal = vscode.window.createTerminal(options);
    terminal.show();
    for (const command of commands) {
      terminal.sendText(command);
    }
  });
  context.subscriptions.push(fix);
}

function deactivate() {}

module.exports = { activate, deactivate };
