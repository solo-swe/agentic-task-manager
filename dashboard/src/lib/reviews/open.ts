import { reviewPageOf } from '../address';
import { currentAddress, navigate } from '../navigation';

/** Open review `reference` of project `project` */
export function openReviewPage(project: string, reference: string): void {
  navigate(reviewPageOf(currentAddress(), project, reference));
}
