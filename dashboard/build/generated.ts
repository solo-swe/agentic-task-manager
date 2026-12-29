import { fileURLToPath } from 'node:url';

/** Where the dashboard's generated TypeScript is written: `.generated/dashboard/`, never committed, atm's types
 * (`api.ts`, `cargo make types`) and the vocabularies (`vocabularies.ts`, build/generate.ts, `pnpm run generate`). The
 * sources import it as `$generated/…` (vite.config.ts, vitest.config.ts). */
export const GENERATED = fileURLToPath(new URL('../../.generated/dashboard', import.meta.url));
