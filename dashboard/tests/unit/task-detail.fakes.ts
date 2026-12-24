// atm's answer for one task (ATM-1222, the details' read), faked from what the test loaded into the page: the task,
// the archive's too, and the tasks of the project it links, as atm-lib's `task_detail` finds them (its own tests have
// its rules). A component test mocks `loadTaskDetail` with `fromLoaded`, and awaits `shown()` after opening a task.
import type { TaskLink } from '$generated/api';
import { flushSync, tick } from 'svelte';
import { parseRef } from '../../src/lib/keys';
import { dashboard } from '../../src/lib/state.svelte';
import type { DetailContent } from '../../src/lib/task-detail';
import type { Task } from '../../src/lib/types';
import { kindOf } from '../../src/lib/vocab';

/** The task of `tasks` a reference names, as atm resolves one (its own tests have the rules): its ID, its key or an
 * alias, any case, `~` before a key dropped */
function named(ref: string, tasks: readonly Task[]): Task | undefined {
  const text = ref
    .trim()
    .replace(/^~(?=.)/, '')
    .toLowerCase();
  return tasks.find(
    (t) =>
      t.id.toLowerCase() === text ||
      t.key?.toLowerCase() === text ||
      (Array.isArray(t.aliases) && t.aliases.some((a) => String(a).toLowerCase() === text)),
  );
}

/** The task `key` names among the loaded tasks and the archive, with the tasks it links; null for none */
export async function fromLoaded(_project: string, key: string): Promise<DetailContent | null> {
  const task = named(key, dashboard.tasks) ?? named(key, dashboard.archive);
  if (!task) return null;
  const archived = !dashboard.taskMap.has(task.id);
  const own = (refs: readonly unknown[] | undefined) =>
    (refs ?? []).filter((r): r is string => typeof r === 'string' && parseRef(r).project === null);
  const ids = [
    ...own(task.dependencies),
    ...own(task.derived?.required_by),
    ...own(task.related),
    ...own(task.derived?.related_by),
    ...own(typeof task.duplicate_of === 'string' ? [task.duplicate_of] : []),
    ...own(task.derived?.duplicated_by),
  ];
  const linked = new Map<string, TaskLink>();
  for (const id of ids) {
    const other: Task | undefined = dashboard.taskMap.get(id) ?? dashboard.archive.find((t) => t.id === id);
    if (!other || linked.has(id) || id === task.id) continue;
    linked.set(id, {
      id,
      ...(other.key ? { key: other.key } : {}),
      name: other.name ?? '',
      ...(other.status ? { status: other.status } : {}),
      ...(other.status && kindOf(dashboard.vocab, other.status) ? { kind: kindOf(dashboard.vocab, other.status) } : {}),
      archived: !dashboard.taskMap.has(id),
    } as TaskLink);
  }
  return { task: { ...task, derived: { ...task.derived, archived } as Task['derived'] }, linked };
}

/** atm's answer is in, and the details show it */
export async function shown(): Promise<void> {
  for (let i = 0; i < 4; i++) await tick();
  flushSync();
}
