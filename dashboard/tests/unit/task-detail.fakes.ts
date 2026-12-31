import type { TaskLink } from '$generated/api';
import { flushSync, tick } from 'svelte';
import { parseRef } from '../../src/lib/keys';
import { dashboard } from '../../src/lib/state.svelte';
import type { DetailContent } from '../../src/lib/task-detail';
import type { Task } from '../../src/lib/types';
import { kindOf } from '../../src/lib/vocab';
import { fixtureArchive, fixtureTasks } from './components.helpers';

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

let held: Promise<void> | null = null;
let failing = false;

/** atm's details fail to load, until called again with false */
export function failDetails(fail = true) {
  failing = fail;
}

/** atm's details wait until the returned release is called */
export function holdDetails(): () => void {
  let release = () => {};
  held = new Promise<void>((resolve) => (release = resolve));
  return () => {
    held = null;
    release();
  };
}

/** The task `key` names among the fixture's tasks and its archive's, with the tasks it links; null for none */
export async function fromLoaded(_project: string, key: string): Promise<DetailContent | null> {
  if (held) await held;
  if (failing) throw new Error('HTTP 500');
  const working = fixtureTasks();
  const isWorking = (id: string) => working.some((t) => t.id === id);
  const task = named(key, working) ?? named(key, fixtureArchive());
  if (!task) return null;
  const archived = !isWorking(task.id);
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
    const other: Task | undefined = [...working, ...fixtureArchive()].find((t) => t.id === id);
    if (!other || linked.has(id) || id === task.id) continue;
    linked.set(id, {
      id,
      ...(other.key ? { key: other.key } : {}),
      name: other.name ?? '',
      ...(other.status ? { status: other.status } : {}),
      ...(other.status && kindOf(dashboard.vocab, other.status) ? { kind: kindOf(dashboard.vocab, other.status) } : {}),
      archived: !isWorking(id),
    } as TaskLink);
  }
  return { task: { ...task, derived: { ...task.derived, archived } as Task['derived'] }, linked };
}

/** atm's answer is in, and the details show it */
export async function shown(): Promise<void> {
  for (let i = 0; i < 4; i++) await tick();
  flushSync();
}
