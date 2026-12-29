// A large project's tasks with realistic fields and times, for the benchmark and the CLI suite's guards.

export const TYPES = ['feature', 'bugfix', 'test', 'infra', 'docs', 'refactor', 'polish'];
export const PRIORITIES = ['P0', 'P1', 'P2', 'P3'];
/** A time `minutes` after the generated project's start */
export const at = (minutes) => new Date(Date.UTC(2026, 0, 1) + minutes * 60_000).toISOString().replace('.000Z', 'Z');
/** `n` words, the same for the same `seed` */
export const words = (n, seed) =>
  Array.from({ length: n }, (_, i) => ['task', 'dashboard', 'agent', 'review', 'merge', 'claim'][(seed + i) % 6]).join(
    ' ',
  );

/** A task file with `n` tasks: 90% done (with notes, actors and a commit), the rest to do; 100 tasks per phase. */
export function generate(n) {
  const tasks = [];
  for (let i = 1; i <= n; i++) {
    const done = i <= n * 0.9;
    const start = i * 10;
    tasks.push({
      id: `T-${String(i).padStart(5, '0')}`,
      name: `Task ${i}: ${words(5, i)}`,
      phase: Math.floor((i - 1) / 100),
      type: TYPES[i % TYPES.length],
      priority: PRIORITIES[i % PRIORITIES.length],
      labels: i % 3 ? ['area-' + (i % 5)] : [],
      description: words(45, i),
      requirements: [`FR-${i % 20}.${i % 7}`],
      use_cases: [],
      status: done ? 'done' : 'todo',
      dependencies: i > 1 ? [`T-${String(i - 1).padStart(5, '0')}`] : [],
      files: [`src/module-${i % 40}.ts`, `tests/module-${i % 40}.test.ts`],
      created_at: at(0),
      created_by: 'Hakan Serce',
      updated_at: at(start + 8),
      ...(done
        ? {
            started_at: at(start),
            started_by: `claude:${(i % 4).toString(16).padStart(8, '0')}`,
            completed_at: at(start + 8),
            completed_by: `claude:${(i % 4).toString(16).padStart(8, '0')}`,
            updated_by: `claude:${(i % 4).toString(16).padStart(8, '0')}`,
            commit: (i * 2654435761).toString(16).padStart(7, '0').slice(0, 7),
            notes: [
              { at: at(start + 8), by: 'claude:0', kind: 'outcome', text: words(20, i) },
              ...(i % 4 === 0 ? [{ at: at(start + 4), by: 'claude:1', kind: 'handoff', text: words(25, i) }] : []),
            ],
          }
        : {}),
    });
  }
  return { meta: { project: `Bench ${n}`, id: `bench${n}` }, tasks };
}
