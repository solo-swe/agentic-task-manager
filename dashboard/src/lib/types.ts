import type { DerivedFacts, ProjectInfo, Task as StoredTask } from '$generated/api';

export type { Note } from '$generated/api';

/** The default statuses; a project may define its own in meta.statuses (see vocab.ts). */
export type KnownStatus = 'todo' | 'in_progress' | 'in_review' | 'blocked' | 'done' | 'skipped';
export type Status = KnownStatus | (string & {});

export type KnownTaskType = 'feature' | 'bugfix' | 'bug' | 'test' | 'infra' | 'docs' | 'refactor' | 'polish';
export type TaskType = KnownTaskType | (string & {});

/** A task: its fields are atm's (atm-common's `Task`, generated into $generated/api.ts). The dashboard reads some of
 * them more narrowly than the file allows, as it always has: every task has its ID, name, type and status, a task
 * from before sprints has a `phase`, and a missing description reads as empty. */
export interface Task extends StoredTask {
  id: string;
  name: string;
  phase: number;
  description: string;
  type: TaskType;
  status: Status;
  /** Its key (`ATM-527`: meta.key and its number), which the API's task views carry beside its UUID in a project with
   * task keys (ADR-007 §1); absent before task keys, where its `id` is what shows (lib/keys.ts) */
  key?: string;
  /** What atm derives for the task (its readiness, what it waits for, …), from the API's v1 tasks route
   * (docs/multi-project-api.md §2.5). Absent for tasks that come without it: the archive's, a linked worktree's copy. */
  derived?: DerivedFacts;
}

export interface TasksFile {
  /** The project's settings as atm serves them (its `meta`) */
  meta?: ProjectInfo;
  tasks?: Task[];
}
