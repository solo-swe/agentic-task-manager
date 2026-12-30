import { getPref, setPref } from '../prefs';

const KEPT = 200;

/** Whether review `reviewId`'s About opens by itself as its page opens: its first time, unless turned off (ATM-1456) */
export function opensAbout(reviewId: string): boolean {
  return getPref('reviewAboutFirstOpen', true) && !getPref('reviewAboutSeen', []).includes(reviewId);
}

/** Review `reviewId`'s About shown: kept, the newest last, the oldest let go past a couple of hundred */
export function aboutSeen(reviewId: string): void {
  const others = getPref('reviewAboutSeen', []).filter((id) => id !== reviewId);
  setPref('reviewAboutSeen', [...others, reviewId].slice(-KEPT));
}
