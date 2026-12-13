// No AI attribution in a commit message (ATM-1018, docs/security-architecture.md I36): the one check the commit-msg
// hook and CI's commit check both run. A message is refused for
// - a `Co-Authored-By:` trailer naming an AI model or assistant,
// - a session trailer (`Claude-Session:`, or any `…-Session:` trailer with a link),
// - a link to an AI chat or coding session, anywhere in it,
// - a "Generated with <assistant>" line.
// A word in the body that is no trailer and no link ("the claude-api skill") is fine.

/** Names of AI models, assistants and the companies' bot addresses, as a trailer would carry them. */
const AI = /\b(claude|anthropic|openai|chatgpt|gpt-?\d[\w.-]*|copilot|gemini|codex|devin|aider|ai assistant)\b/i;

/** Links to a chat or a coding session with an assistant. */
const SESSION_LINK =
  /\bhttps?:\/\/(?:www\.)?(?:claude\.ai\/(?:chat|code|share|project)|chatgpt\.com\/(?:c|share|codex)|chat\.openai\.com\/(?:c|share)|gemini\.google\.com\/(?:app|share)|copilot\.microsoft\.com)\b/i;

/** A git trailer line: `Token: value`, the token letters, digits and dashes. */
const TRAILER = /^([A-Za-z][A-Za-z0-9-]*):\s*(.*)$/;

/**
 * What in `message` is AI attribution, a line each with why; empty when there is none. Git's comment lines (`#`) and
 * what follows its scissors line are left out, as git leaves them out of the commit.
 * @param {string} message
 * @returns {string[]}
 */
export function attributionProblems(message) {
  const problems = [];
  for (const raw of message.split('\n')) {
    if (raw.startsWith('# ------------------------ >8 ------------------------')) break;
    if (raw.startsWith('#')) continue;
    const line = raw.trim();
    const trailer = TRAILER.exec(line);
    if (trailer) {
      const [, token, value] = trailer;
      const key = token.toLowerCase();
      if (key === 'co-authored-by' && AI.test(value)) {
        problems.push(`"${line}": a Co-Authored-By trailer naming an AI assistant`);
        continue;
      }
      if (key.endsWith('-session') && (AI.test(token) || /https?:\/\//.test(value))) {
        problems.push(`"${line}": a session trailer`);
        continue;
      }
    }
    if (SESSION_LINK.test(line)) {
      problems.push(`"${line}": a link to an AI session`);
      continue;
    }
    if (/^(?:\S+\s+)?generated (?:with|by)\b/i.test(line) && AI.test(line)) {
      problems.push(`"${line}": a "generated with" line naming an AI assistant`);
    }
  }
  return problems;
}
