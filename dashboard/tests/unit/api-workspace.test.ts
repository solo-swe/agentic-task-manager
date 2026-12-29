import { afterEach, describe, expect, it } from 'vitest';
import { apiWorkspace, setApiWorkspace, workspacePrefix } from '../../src/lib/api/workspace';

describe('the workspace requests go to', () => {
  afterEach(() => setApiWorkspace('default'));

  it('is `default`, with no prefix, until another is set; none given is `default` again', () => {
    expect([apiWorkspace(), workspacePrefix()]).toEqual(['default', null]);
    setApiWorkspace('a b/c');
    expect([apiWorkspace(), workspacePrefix()]).toEqual(['a b/c', '/api/v2/workspaces/a%20b%2Fc']);
    setApiWorkspace('');
    expect([apiWorkspace(), workspacePrefix()]).toEqual(['default', null]);
  });
});
