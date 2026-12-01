import info from 'virtual:atm-plugin-info';

/** atm's name, author, license and links, from Cargo.toml at build time (see build/plugin-info.ts). */
export interface PluginInfo {
  /** The short name, `atm` */
  name: string;
  /** "Agentic Task Manager" */
  fullName: string;
  description: string;
  version: string;
  author: string;
  license: string;
  repository: string;
  /** Copyright year: the year of the newest release */
  year: string;
}

export const pluginInfo: PluginInfo = info;

/** The licenses' names as people read them, by their SPDX IDs (Cargo.toml's `license`) */
const LICENSE_NAMES: Record<string, string> = {
  'Apache-2.0': 'Apache License 2.0',
  MIT: 'MIT License',
};

/** A license's name: "Apache License 2.0" for `Apache-2.0`; another ID as it is, with "License" after it */
export function licenseName(license: string): string {
  return LICENSE_NAMES[license] ?? `${license} License`;
}

/** "© 2026 Hakan Serce · Apache License 2.0" */
export function copyright({ year, author, license }: PluginInfo): string {
  return `© ${year} ${author} · ${licenseName(license)}`;
}
