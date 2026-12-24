import type { ArchiveHint } from '$generated/api';

function formatSize(bytes: number): string {
  return bytes >= 1_048_576 ? `${(bytes / 1_048_576).toFixed(1)} MB` : `${Math.floor(bytes / 1024)} KB`;
}

/** The footer's notice for atm's hint; null without one (tasks.json isn't over meta.archive's thresholds). */
export function archiveNotice(hint: ArchiveHint | null | undefined): string | null {
  if (!hint || !hint.archivable) return null;
  const n = hint.archivable;
  return `tasks.json is ${formatSize(hint.bytes)}: \`atm archive\` would move ${n} finished task${n === 1 ? '' : 's'} to tasks-archive.json`;
}
