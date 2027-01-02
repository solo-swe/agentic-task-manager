// The label a build from a checkout carries beside atm's version (ATM-1497): its branch (none on a detached HEAD) and
// short commit, and `dirty` when tracked files are changed. Prints nothing outside a git checkout.
import { execFileSync } from 'node:child_process';

const git = (...args) => execFileSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();

try {
  const branch = git('rev-parse', '--abbrev-ref', 'HEAD');
  const commit = git('rev-parse', '--short=7', 'HEAD');
  const dirty = git('status', '--porcelain', '--untracked-files=no') !== '';
  const named = branch === 'HEAD' ? [] : [branch];
  process.stdout.write([...named, commit, ...(dirty ? ['dirty'] : [])].join('.'));
} catch {
  process.stdout.write('');
}
