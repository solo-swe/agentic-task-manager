// What a review's page and the reviews list say of who listens to it (ATM-1157)
import { describe, expect, it } from 'vitest';
import { listeningNotice } from '../../src/lib/reviews/listening';

describe('listeningNotice', () => {
  it('says no one is listening when no one answers it or its agent is away, with the command that takes it', () => {
    for (const listener of [{ kind: 'no_one' as const }, { kind: 'away' as const, actor: 'claude:1' }]) {
      expect(listeningNotice(listener, 'CR-7')).toEqual({
        kind: 'unheard',
        text: 'No one is listening',
        title: 'Nothing will act on this until an agent takes it over (atm review adopt CR-7)',
      });
    }
  });

  it('says it is not known here for an agent never seen on this machine', () => {
    expect(listeningNotice({ kind: 'elsewhere', actor: 'claude:1' }, 'CR-7')).toEqual({
      kind: 'unknown',
      text: 'Listening: not known here',
      title: "CR-7 is claude:1's, on another clone: whether it listens isn't known here",
    });
  });

  it('says nothing while its agent listens, for a person, or with no listener (an older atm, a live or ended review)', () => {
    expect(listeningNotice({ kind: 'watching', actor: 'claude:1' }, 'CR-7')).toBeNull();
    expect(listeningNotice({ kind: 'person', actor: 'Ana' }, 'CR-7')).toBeNull();
    expect(listeningNotice(null, 'CR-7')).toBeNull();
    expect(listeningNotice(undefined, 'CR-7')).toBeNull();
  });
});
