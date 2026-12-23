// Whether anyone listens to an open review (ATM-1157, docs/review-ownership-design.md §2.4): what its page and the
// reviews list say when nothing will act on it until an agent takes it over, or when that isn't known here.
import type { ReviewListener } from '$generated/api';

/** A notice on a review: its words, and the longer why on hover */
export interface ListeningNotice {
  /** `unheard`: no one listens; `unknown`: its agent isn't known on this machine */
  kind: 'unheard' | 'unknown';
  text: string;
  title: string;
}

/** What to say of `listener` on review `reference`; null when someone listens or a person answers it (or atm didn't
 * say: an older atm, a live or ended review). Approving stays possible either way: an approval needs no one to act on
 * it at once. */
export function listeningNotice(
  listener: ReviewListener | null | undefined,
  reference: string,
): ListeningNotice | null {
  if (!listener) return null;
  switch (listener.kind) {
    case 'away':
    case 'no_one':
      return {
        kind: 'unheard',
        text: 'No one is listening',
        title: `Nothing will act on this until an agent takes it over (atm review adopt ${reference})`,
      };
    case 'elsewhere':
      return {
        kind: 'unknown',
        text: 'Listening: not known here',
        title: `${reference} is ${listener.actor}'s, on another clone: whether it listens isn't known here`,
      };
    default:
      return null;
  }
}
