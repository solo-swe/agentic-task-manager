// Connecting the user's agents from the atm app (T-458): the app's `agents_status` and `connect_agents` commands, the
// same atm-lib code as `atm agents status` and `atm agents install`. They have no REST route: atm serve never writes
// into the user's harness folders, so in the browser the dialog shows the command to run instead.
import { invoke } from '@tauri-apps/api/core';
import type { FolderSkills, SkillInstallReport } from '$generated/api';

/** The harnesses atm knows, with their skills' state */
export function agentsStatus(): Promise<FolderSkills[]> {
  return invoke<FolderSkills[]>('agents_status');
}

/** Put this version's skills where `harness` reads the user's: only on the user's click */
export function connectAgents(harness: string): Promise<SkillInstallReport> {
  return invoke<SkillInstallReport>('connect_agents', { harness });
}

/** Whether every one of atm's skills is there for this harness, as this version has them */
export function connected(status: FolderSkills): boolean {
  return status.skills.length > 0 && status.skills.every((s) => s.state === 'linked' || s.state === 'copied');
}
