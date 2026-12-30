import { beforeEach, describe, expect, it } from 'vitest';
import { setPref, getPref } from '../../src/lib/prefs';
import { aboutSeen, opensAbout } from '../../src/lib/reviews/about-seen';

beforeEach(() => localStorage.clear());

describe('a review never opened here', () => {
  it('should open its About by itself', () => {
    expect(opensAbout('r1')).toBe(true);
  });

  it('with the first open turned off, should not', () => {
    setPref('reviewAboutFirstOpen', false);
    expect(opensAbout('r1')).toBe(false);
  });
});

describe('a review whose About was shown', () => {
  it('should not open it by itself again, and another review still should', () => {
    aboutSeen('r1');
    expect(opensAbout('r1')).toBe(false);
    expect(opensAbout('r2')).toBe(true);
  });

  it('shown again should be kept once, the newest last', () => {
    aboutSeen('r1');
    aboutSeen('r2');
    aboutSeen('r1');
    expect(getPref('reviewAboutSeen', [])).toEqual(['r2', 'r1']);
  });
});

describe('more reviews shown than are kept', () => {
  it('should let the oldest go, so it opens by itself again', () => {
    for (let n = 0; n <= 200; n++) aboutSeen(`r${n}`);
    expect(getPref('reviewAboutSeen', [])).toHaveLength(200);
    expect(opensAbout('r0')).toBe(true);
    expect(opensAbout('r200')).toBe(false);
  });
});
