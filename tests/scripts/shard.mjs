// Which of the CLI suite's files a shard runs (ATM-1004): CI splits the suite across machines where it is slow
// (Windows, where each process starts several times slower), `node tests/scripts/run.mjs --shard=N/M`.

/** `--shard=N/M` among the arguments: the shard (1 to M) and how many there are, or null for the whole suite. Refuses
 * one that can't be one, so a typo never quietly runs nothing. */
export function shardOption(args) {
  const arg = args.find((a) => a.startsWith('--shard='));
  if (!arg) return null;
  const match = /^--shard=(\d+)\/(\d+)$/.exec(arg);
  const index = match ? Number(match[1]) : NaN;
  const count = match ? Number(match[2]) : NaN;
  if (!(count >= 1 && index >= 1 && index <= count)) {
    throw new Error(`${arg} isn't a shard: --shard=N/M, N from 1 to M`);
  }
  return { index, count };
}

/** The files shard `index` of `count` runs: every count-th of them by name, from the index-th, so each file runs in
 * exactly one shard, the shards differ by one file at most, and files that sort together (an area's) are spread out */
export function shardFiles(files, { index, count }) {
  return [...files].sort().filter((_, i) => i % count === index - 1);
}
