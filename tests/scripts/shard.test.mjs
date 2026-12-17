// The CLI suite's shards (tests/scripts/shard.mjs, ATM-1004): which files each runs
import assert from 'node:assert/strict';
import { describe, test } from 'node:test';
import { shardFiles, shardOption } from './shard.mjs';

const FILES = [
  'b.test.mjs',
  'a.test.mjs',
  'reviews/x.test.mjs',
  'c.test.mjs',
  'd.test.mjs',
  'e.test.mjs',
  'f.test.mjs',
];

describe('shards', () => {
  for (const count of [1, 2, 3]) {
    test(`${count} shard(s): every file runs in exactly one, and they differ by one file at most`, () => {
      const shards = Array.from({ length: count }, (_, i) => shardFiles(FILES, { index: i + 1, count }));
      assert.deepEqual(shards.flat().sort(), [...FILES].sort());
      const sizes = shards.map((s) => s.length);
      assert.ok(Math.max(...sizes) - Math.min(...sizes) <= 1, `sizes ${sizes}`);
    });
  }

  test('by name, every count-th from the shard’s own', () => {
    assert.deepEqual(shardFiles(FILES, { index: 1, count: 2 }), [
      'a.test.mjs',
      'c.test.mjs',
      'e.test.mjs',
      'reviews/x.test.mjs',
    ]);
    assert.deepEqual(shardFiles(FILES, { index: 2, count: 2 }), ['b.test.mjs', 'd.test.mjs', 'f.test.mjs']);
  });

  test('more shards than files: the last ones run nothing', () => {
    assert.deepEqual(shardFiles(['a.test.mjs'], { index: 2, count: 3 }), []);
  });

  test('--shard=N/M is read; without it, the whole suite', () => {
    assert.deepEqual(shardOption(['--quiet', '--shard=2/3']), { index: 2, count: 3 });
    assert.equal(shardOption(['--quiet']), null);
  });

  for (const bad of ['--shard=0/2', '--shard=3/2', '--shard=1/0', '--shard=1', '--shard=a/b', '--shard=']) {
    test(`${bad} is refused, never a run of nothing`, () => {
      assert.throws(() => shardOption([bad]), /isn't a shard/);
    });
  }
});
