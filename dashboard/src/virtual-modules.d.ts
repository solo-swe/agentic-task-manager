declare module 'virtual:atm-changelog' {
  const entries: import('./lib/changelog').ChangelogEntry[];
  export default entries;
}

declare module 'virtual:atm-help' {
  /** docs/help.md, as written */
  const text: string;
  export default text;
}

declare module 'virtual:atm-compmd' {
  /** The CompMD version the build ships in dist/assets/compmd/<version>/ */
  export const version: string;
  /** CompMD's license and site, for About */
  export const license: string;
  export const homepage: string;
}

declare module 'virtual:atm-corridor' {
  /** The corridor version atm is built with (Cargo.lock), its license and its repository, for About */
  export const version: string;
  export const license: string;
  export const repository: string;
}

declare module 'virtual:atm-plugin-info' {
  const info: import('./lib/plugin-info').PluginInfo;
  export default info;
}
