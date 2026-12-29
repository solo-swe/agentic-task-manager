import type { HistoryNode, TaskHistory } from '$generated/api';
import type { Task } from '../../src/lib/types';
import { DEFAULT_VOCABULARY, kindOf } from '../../src/lib/vocab';

function node(task: Task): HistoryNode {
  const set = (name: string, value: unknown) => (value === undefined || value === null ? {} : { [name]: value });
  return {
    id: task.id,
    name: task.name ?? '',
    ...set('type', task.type),
    ...set('status', task.status),
    ...set('kind', task.status ? kindOf(DEFAULT_VOCABULARY, task.status) : undefined),
    priority: 'P2',
    labels: [],
    components: [],
    dependencies: [],
    ...set('created_at', task.created_at),
    ...set('started_at', task.started_at),
    ...set('completed_at', task.completed_at),
    with_user: false,
    agent_work: task.status !== 'done',
    reviews: [],
    blocks: [],
  } as HistoryNode;
}

export const fakeHistory = {
  answer: { working: [], archived: [] } as TaskHistory,
  /** atm answers with these tasks, and these archived */
  of(working: Task[], archived: Task[] = []) {
    this.answer = { working: working.map(node), archived: archived.map(node) };
  },
  async load(): Promise<TaskHistory> {
    return fakeHistory.answer;
  },
};
