import { afterEach, describe, expect, it } from 'vitest';
import { machineDialog, openAddMachine } from '../../src/lib/machines/target.svelte';
import { dashboard } from '../../src/lib/state.svelte';

// ATM-1038: what the Add machine dialog is opened for
describe('opening the Add machine dialog', () => {
  afterEach(() => dashboard.closeDialog());

  it('for a machine only, by default, forgetting what it was opened for before', () => {
    openAddMachine({ workspace: 'work', machine: { id: 'box', name: 'Box' } });
    openAddMachine();
    expect(machineDialog).toEqual({ workspace: null, machine: null });
    expect(dashboard.dialog).toBe('add-machine');
  });

  it('for a workspace, and a machine added before', () => {
    openAddMachine({ workspace: 'work' });
    expect(machineDialog).toEqual({ workspace: 'work', machine: null });
    openAddMachine({ workspace: 'work', machine: { id: 'box', name: 'Box' } });
    expect(machineDialog).toEqual({ workspace: 'work', machine: { id: 'box', name: 'Box' } });
  });
});
