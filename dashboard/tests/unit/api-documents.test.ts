import { afterEach, describe, expect, it, vi } from 'vitest';
import type { DocumentList } from '$generated/api';
import { loadDocuments } from '../../src/lib/api/documents';
import { documentsUrl, type Fetch } from '../../src/lib/api/http';
import { callFor } from '../../src/lib/api/ipc';
import { setApiWorkspace } from '../../src/lib/api/workspace';

// The documents' listing client (lib/api/documents.ts, ATM-766), its route and the app's command for it. The
// transport is stubbed: fetch.

afterEach(() => setApiWorkspace('default'));

const answering = (body: unknown, status = 200) =>
  vi.fn(async () => new Response(JSON.stringify(body), { status, headers: { ETag: '"d1"' } })) as unknown as Fetch;

describe('the listing’s route', () => {
  it('every document, or those a search names (trimmed, encoded); another workspace’s v2 route', () => {
    expect(documentsUrl('p1')).toBe('/api/v1/projects/p1/documents');
    expect(documentsUrl('p1', '  ')).toBe('/api/v1/projects/p1/documents');
    expect(documentsUrl('p1', ' the design & more ')).toBe('/api/v1/projects/p1/documents?q=the%20design%20%26%20more');
    setApiWorkspace('w');
    expect(documentsUrl('p1', 'x')).toBe('/api/v2/workspaces/w/projects/p1/documents?q=x');
  });

  it('in the app, the project_documents command with the search', () => {
    expect(callFor(documentsUrl('p1', 'adr'))).toEqual({
      command: 'project_documents',
      args: { workspace: 'default', project: 'p1', q: 'adr' },
    });
  });
});

describe('loadDocuments', () => {
  it('atm’s listing as it answers it (its own type, ATM-1200), with its validators', async () => {
    const listing: DocumentList = {
      git: true,
      more: 3,
      documents: [
        { path: 'README.md', title: 'Read me', bytes: 12, modified_at: '2026-11-24T10:00:00Z', tracked: true },
      ],
      submodules: [{ path: 'vendor/lib', checked_out: false }],
    };
    const fetch = answering(listing);
    const result = await loadDocuments('p1', 'read', fetch);
    expect((fetch as unknown as { mock: { calls: unknown[][] } }).mock.calls[0][0]).toBe(
      '/api/v1/projects/p1/documents?q=read',
    );
    expect(result).toEqual({ unchanged: false, listing, validators: { etag: '"d1"' } });
  });

  it('asked again with its validators: a 304 is unchanged; an error rejects', async () => {
    const fetch = vi.fn(async () => new Response(null, { status: 304 })) as unknown as Fetch;
    expect(await loadDocuments('p1', '', fetch, { etag: '"d1"' })).toEqual({ unchanged: true });
    await expect(loadDocuments('p1', '', answering({ error: 'refused' }, 400))).rejects.toThrow('HTTP 400');
  });
});
