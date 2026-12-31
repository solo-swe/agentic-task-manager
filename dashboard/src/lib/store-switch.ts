import type { StoreSwitch } from '$generated/api';

/** What a store switch this clone can't follow yet says to the user (ADR-022 §9): where the project moved, and what to
 * do to follow it, as atm says it on the command line */
export function storeSwitchLine(waiting: StoreSwitch): string {
  const store = waiting.part === 'tasks' ? waiting.to.store : waiting.to.reviews;
  const todo = waiting.needs.kind === 'needs_user' ? waiting.needs.step : 'update atm';
  return `This project moved to ${store}: ${todo} to follow it.`;
}
