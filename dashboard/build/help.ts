import { readFileSync } from 'node:fs';
import type { Plugin } from 'vite';

const ID = 'virtual:atm-help';
const RESOLVED_ID = '\0' + ID;

export function helpModule(helpPath: string): Plugin {
  return {
    name: 'atm-help',
    resolveId: (id) => (id === ID ? RESOLVED_ID : undefined),
    load(id) {
      if (id !== RESOLVED_ID) return;
      this.addWatchFile(helpPath);
      return `export default ${JSON.stringify(readFileSync(helpPath, 'utf8'))};\n`;
    },
  };
}
