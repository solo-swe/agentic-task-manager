// The Help page's topics (ATM-964, docs/settings-page-design.md §4): the Help text's `##` headings, each a topic with
// the text under it, after an introduction, the text before the first. The introduction's "Jump to:" line goes: the
// topics' list beside the text is where to jump from.
import { slug } from './compmd';

/** A topic of the Help text: its heading's slug (as its old anchor, `#the-task-details`), its title and its text */
export interface HelpTopic {
  slug: string;
  title: string;
  text: string;
}

/** The introduction's slug and title: the text before the first heading */
export const INTRODUCTION = { slug: 'introduction', title: 'Introduction' } as const;

/** The introduction's text without its "Jump to:" paragraph */
function withoutJumpTo(text: string): string {
  return text
    .split(/\n{2,}/)
    .filter((paragraph) => !paragraph.trimStart().startsWith('Jump to:'))
    .join('\n\n');
}

/** The topics of Help text `markdown`, in its order; a heading in a fenced code block is code, not a topic. An empty
 * introduction is left out */
export function helpTopics(markdown: string): HelpTopic[] {
  const topics: HelpTopic[] = [];
  let current: { slug: string; title: string } = INTRODUCTION;
  let lines: string[] = [];
  let fenced = false;
  const close = () => {
    const intro = current.slug === INTRODUCTION.slug;
    const text = (intro ? withoutJumpTo(lines.join('\n')) : lines.join('\n')).trim();
    if (text || !intro) topics.push({ ...current, text });
  };
  for (const line of markdown.split('\n')) {
    if (/^\s*(```|~~~)/.test(line)) fenced = !fenced;
    const heading = fenced ? null : /^## +(.+?)\s*#*\s*$/.exec(line);
    if (heading) {
      close();
      current = { slug: slug(heading[1]), title: heading[1] };
      lines = [];
    } else {
      lines.push(line);
    }
  }
  close();
  return topics;
}

/** The topic `id` names in `topics`, else the first */
export function topicOf(topics: readonly HelpTopic[], id: string | null): HelpTopic | undefined {
  return topics.find((t) => t.slug === id) ?? topics[0];
}
