#!/usr/bin/env node
// The atm app's update manifest for a release (T-483): `latest.json`, which the app's updater reads from the latest
// published release (app/src-tauri/src/updates.rs). It names each platform's signed updater artifact with its
// signature, and the version's What's new as its notes, which the app shows before it asks to install:
// - macOS: the app's archive (Tauri's `Agentic Task Manager.app.tar.gz`, one universal archive for both architectures),
//   `atm-app-<version>-universal.app.tar.gz`;
// - Windows (ATM-1011): the NSIS installer itself, which the updater runs, `atm-app-<version>-x86_64-setup.exe`.
// Each beside its signature (`<file>.sig`), in the folder the release workflow gathers both apps' artifacts in; both
// must be there. Nothing in it is trusted without the signature, which the app checks against its built-in public key.
//
// Usage: node packaging/updater-manifest.mjs <version> <WHATS-NEW.md> <folder of the apps' artifacts>
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';

const [version, whatsNew, folder] = process.argv.slice(2);
if (!version || !whatsNew || !folder) {
  console.error('usage: updater-manifest.mjs <version> <WHATS-NEW.md> <folder of the apps’ artifacts>');
  process.exit(1);
}
if (!/^\d+\.\d+\.\d+$/.test(version)) {
  console.error(`updater-manifest.mjs: ${version} isn't a version (MAJOR.MINOR.PATCH)`);
  process.exit(1);
}

/** The version's entry in What's new: its bullets, without the heading */
function notesOf(text, wanted) {
  const lines = text.split('\n');
  const start = lines.findIndex((line) => line.startsWith(`## [${wanted}]`));
  if (start < 0) return null;
  const end = lines.findIndex((line, i) => i > start && line.startsWith('## '));
  return lines
    .slice(start + 1, end < 0 ? undefined : end)
    .join('\n')
    .trim();
}

const notes = notesOf(readFileSync(whatsNew, 'utf8'), version);
if (!notes) {
  console.error(`updater-manifest.mjs: ${whatsNew} has no entry for ${version}`);
  process.exit(1);
}

/** A platform's entry: its artifact's download address and its signature */
function entry(artifact) {
  const signatureFile = path.join(folder, `${artifact}.sig`);
  if (!existsSync(path.join(folder, artifact)) || !existsSync(signatureFile)) {
    console.error(`updater-manifest.mjs: ${folder} needs ${artifact} and ${artifact}.sig`);
    process.exit(1);
  }
  const signature = readFileSync(signatureFile, 'utf8').trim();
  const url = `https://github.com/solo-swe/agentic-task-manager/releases/download/v${version}/${artifact}`;
  return { signature, url };
}

// One universal archive serves both Mac architectures
const mac = entry(`atm-app-${version}-universal.app.tar.gz`);
const windows = entry(`atm-app-${version}-x86_64-setup.exe`);
const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString().replace(/\.\d{3}Z$/, 'Z'),
  platforms: { 'darwin-aarch64': mac, 'darwin-x86_64': mac, 'windows-x86_64': windows },
};
process.stdout.write(`${JSON.stringify(manifest, null, 2)}\n`);
