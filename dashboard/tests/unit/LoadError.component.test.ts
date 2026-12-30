import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import LoadError from '../../src/lib/shell/LoadError.svelte';
import { dashboard } from '../../src/lib/state.svelte';
import { loadIntoDashboard } from './components.helpers';

describe('LoadError', () => {
  beforeEach(() => loadIntoDashboard({ tasks: [] }));

  it.each([
    ['loading, no error yet', false, null, false],
    ['loaded, no error', true, null, false],
    ['loaded, then a reload failed', true, 'HTTP 500', false],
    ['never loaded, and failed', false, 'HTTP 502', true],
    ['never loaded, failed with an empty message', false, '', true],
  ])('%s', (_, loaded, loadError, shown) => {
    dashboard.loaded = loaded;
    dashboard.loader.loadError = loadError;
    const { container } = render(LoadError);
    const alert = container.querySelector('#load-error');
    expect(alert !== null).toBe(shown);
    if (shown) {
      expect(alert).toHaveAttribute('role', 'alert');
      expect(alert).toHaveTextContent('Couldn’t load this project');
      expect(alert).not.toHaveTextContent('atm-serve');
    }
  });

  it('says why in the person’s words, what atm said folded under Details (ATM-1411)', () => {
    dashboard.loaded = false;
    dashboard.loader.loadError = 'HTTP 413';
    const { container } = render(LoadError);
    expect(container.querySelector('#load-error-why')).toHaveTextContent('too large to bring over in one piece');
    const details = container.querySelector('details')!;
    expect(details.open).toBe(false);
    expect(details).toHaveTextContent('HTTP 413');
  });

  it('Try again loads the project again', async () => {
    dashboard.loaded = false;
    dashboard.loader.loadError = 'HTTP 500';
    const load = vi.spyOn(dashboard.loader, 'load').mockResolvedValue();
    const { container } = render(LoadError);
    await fireEvent.click(container.querySelector('#load-error-retry')!);
    await waitFor(() => expect(load).toHaveBeenCalled());
    load.mockRestore();
  });
});
