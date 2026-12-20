// @vitest-environment node
// The CI workflow keeps its hardening (docs/security-architecture.md I18, I19; T-230): a read-only token, no stored
// credentials, actions pinned by commit SHA and container images by digest; the release workflows the same, but for
// the one job that drafts a release; and Dependabot's updates come grouped.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const workflow = readFileSync(new URL('../../../.github/workflows/ci.yml', import.meta.url), 'utf8');
const lines = workflow.split('\n');

describe('CI workflow hardening (T-230)', () => {
  it('the token can only read the repository', () => {
    expect(workflow).toMatch(/^permissions:\n {2}contents: read$/m);
  });

  it('every action is pinned to a full commit SHA, with its version as a comment', () => {
    const uses = lines.filter((line) => /^\s*-?\s*uses:/.test(line));
    expect(uses.length).toBeGreaterThan(0);
    for (const line of uses) expect(line).toMatch(/uses: [\w.-]+\/[\w.-]+@[0-9a-f]{40} # v\d+/);
  });

  it('every checkout drops its credentials', () => {
    const checkouts = lines.flatMap((line, i) => (/uses: actions\/checkout@/.test(line) ? [i] : []));
    expect(checkouts.length).toBeGreaterThan(0);
    for (const i of checkouts) expect(lines.slice(i + 1, i + 3).join('\n')).toMatch(/persist-credentials: false/);
  });

  it('pnpm and ast-grep come at a fixed version, and pnpm installs exactly the lockfile (T-427)', () => {
    const installs = lines.filter((line) => /pnpm install|npm (ci|install)/.test(line));
    expect(installs.length).toBeGreaterThan(0);
    for (const line of installs) {
      if (/npm install --global/.test(line)) expect(line).toMatch(/ (pnpm|@ast-grep\/cli)@\d+\.\d+\.\d+$/);
      else expect(line).toMatch(/pnpm install --frozen-lockfile$/);
    }
  });

  it('installs no Python packages: Typer and Click are vendored (T-425)', () => {
    expect(lines.filter((line) => /pip install/.test(line))).toEqual([]);
  });

  it('every container image is pinned by digest', () => {
    const images = lines.filter((line) => /^\s*(container|image):/.test(line) && !line.includes('${{'));
    expect(images.length).toBeGreaterThan(0);
    for (const line of images) expect(line).toMatch(/@sha256:[0-9a-f]{64}\s*$/);
  });

  it('every runner image is pinned, never a -latest label (ATM-487)', () => {
    const images = [
      ...lines.filter((line) => /^\s+runs-on: /.test(line) && !line.includes('${{')).map((l) => l.split(': ')[1]),
      ...[...workflow.matchAll(/\bos: ([\w.-]+)/g)].map((m) => m[1]),
    ];
    expect(images.length).toBeGreaterThan(0);
    for (const image of images) expect(image).toMatch(/^(ubuntu|macos|windows)-\d[\d.]*(-arm)?$/);
  });

  // ADR-016 §1 (ATM-1003): the build's cache is saved from a push to any of this repository's branches, which only that
  // branch reads; every other cache from main only. None from a pull request's run or a dispatch
  it('the build’s cache is saved from pushes, every other cache from main only (ATM-487, ADR-016, I19)', () => {
    const caches = lines.flatMap((line, i) => (/uses: Swatinem\/rust-cache@/.test(line) ? [i] : []));
    expect(caches.length).toBeGreaterThan(0);
    /** The job a line is in: the last job key (`  rust-build:`) above it */
    const jobOf = (i: number) => {
      for (let j = i; j >= 0; j -= 1) {
        const key = /^ {2}([\w-]+):$/.exec(lines[j]);
        if (key) return key[1];
      }
      return undefined;
    };
    const saves = caches.map((i) => [
      jobOf(i),
      lines
        .slice(i + 1, i + 3)
        .join('\n')
        .match(/save-if: (.*)$/m)?.[1],
    ]);
    expect(saves).toContainEqual(['rust-build', "${{ github.event_name == 'push' }}"]);
    for (const [job, saveIf] of saves)
      if (job !== 'rust-build') expect([job, saveIf]).toEqual([job, "${{ github.ref == 'refs/heads/main' }}"]);
  });
});

// ADR-015: a sprint branch is tested as its code changes, and one run shows every failure (ATM-993)
describe('when CI runs, and what a run reports (ATM-993)', () => {
  it('every branch’s push runs, except one that changes only the task folder', () => {
    expect(workflow).toMatch(
      /^ {2}push:\n {4}branches: \["\*\*"\]\n {4}paths-ignore: \["\.agentic-task-manager\/\*\*"\]$/m,
    );
  });

  it('the Rust tests run under a pinned cargo-nextest that doesn’t stop at the first failure', () => {
    expect(lines.filter((line) => /run: .*cargo test(?! --doc)/.test(line))).toEqual([]);
    // Its published binary at a pinned version, checksum-checked by the action, never compiled (ATM-1000)
    expect(workflow).toMatch(
      /^ {6}- uses: taiki-e\/install-action@[0-9a-f]{40} # v[\d.]+\n {8}with:\n {10}tool: cargo-nextest@\d+\.\d+\.\d+\n {10}fallback: none$/m,
    );
    expect(lines.filter((line) => /cargo install cargo-nextest/.test(line))).toEqual([]);
    expect(workflow).toMatch(
      /^ {6}- run: cargo-nextest nextest run --archive-file target\/nextest-archive\.tar\.zst --no-fail-fast$/m,
    );
  });

  // ATM-1001: clippy and the tests each compiled the workspace, one after the other (23 min on Windows)
  it('the workspace compiles once per platform: the tests and the suite run from the build job’s archive', () => {
    const jobs = workflow.split(/^ {2}(?=[\w-]+:\n)/m).slice(1);
    const job = (id: string) => jobs.find((j) => j.startsWith(`${id}:`)) ?? '';
    expect(job('rust-build')).toMatch(
      /^ {6}- run: cargo nextest archive --workspace --locked --archive-file target\/nextest-archive\.tar\.zst$/m,
    );
    // The jobs that run what it built wait for it, and compile nothing
    for (const id of ['rust-test', 'cli-suite']) {
      expect(job(id), id).toMatch(/^ {4}needs: rust-build$/m);
      expect(job(id), id).toMatch(/name: rust-build-\$\{\{ matrix\.platform \}\}/);
      expect(job(id), id).not.toMatch(/run: cargo (build|nextest run|test|clippy)/);
    }
    // Clippy beside the build, not before it
    expect(job('clippy')).not.toMatch(/^ {4}needs:/m);
    expect(job('clippy')).toMatch(/^ {6}- run: cargo clippy --all-targets --locked -- -D warnings$/m);
    // No other job compiles the workspace's tests or runs clippy
    const compiling = jobs.filter((j) => /run: cargo (nextest (run|archive)|test|clippy)/.test(j));
    expect(compiling.map((j) => j.split(':')[0]).sort()).toEqual(['clippy', 'rust-build']);
  });

  it('every commit not on main yet is checked for AI attribution, with the history fetched (I36, ATM-1018)', () => {
    expect(workflow).toMatch(
      /^ {6}- name: No AI attribution in the commits\n {8}working-directory: \.\n {8}run: node \.githooks\/check-commits\.mjs origin\/main\.\.HEAD$/m,
    );
    expect(workflow).toMatch(/^ {10}fetch-depth: 0$/m);
  });
});

// The ruleset requires one check, the gate job's (I21, ATM-1005): jobs are split, renamed or added without touching it
describe('the ruleset requires the gate, which needs every job (ATM-487, ATM-1005)', () => {
  const ruleset = JSON.parse(readFileSync(new URL('../../../.github/rulesets/main.json', import.meta.url), 'utf8')) as {
    rules: { type: string; parameters?: { required_status_checks?: { context: string }[] } }[];
  };
  const required = ruleset.rules
    .flatMap((rule) => rule.parameters?.required_status_checks ?? [])
    .map((check) => check.context);
  /** ci.yml's jobs, each from its key to the next (only under `jobs:`, where the triggers' keys aren't) */
  const jobs = workflow
    .slice(workflow.indexOf('\njobs:\n'))
    .split(/^ {2}(?=[\w-]+:\n)/m)
    .slice(1);
  const gate = jobs.find((job) => job.startsWith('ci-passed:')) ?? '';

  it('the ruleset requires CI passed, and only it', () => {
    expect(required).toEqual(['CI passed']);
    expect(gate).toMatch(/^ {4}name: CI passed$/m);
  });

  // A job left out of the gate's needs could fail and the pull request still merge
  it('the gate needs every other job in ci.yml', () => {
    const ids = jobs.map((job) => job.split(':')[0]).filter((id) => id !== 'ci-passed');
    const needs = /^ {4}needs: \[(.+)\]$/m.exec(gate)?.[1].split(', ') ?? [];
    expect(needs.sort()).toEqual(ids.sort());
  });

  // A skipped job reports Success to a required check: the gate fails on one, as on a failure or a cancellation, and
  // runs whatever happened to the jobs it needs (a probe repository showed all three, ATM-1005)
  it('the gate always runs, and fails unless every job it needs succeeded', () => {
    expect(gate).toMatch(/^ {4}if: \$\{\{ always\(\) \}\}$/m);
    expect(gate).toContain(
      "if: ${{ contains(needs.*.result, 'failure') || contains(needs.*.result, 'cancelled') || contains(needs.*.result, 'skipped') }} # american-english: keep (GitHub's result)\n        run: exit 1", // american-english: keep
    );
  });

  // ADR-016 §2: the release PR gets CI passed from its branch's push run; a pull request run would post another check
  // of that name on the same commit, and a skipped one would report Success under it
  it('no pull request runs ci.yml directly: a fork’s runs it through ci-fork.yml, under that workflow’s job name', () => {
    expect(workflow).not.toMatch(/^ {2}pull_request(_target)?:/m);
    expect(workflow).toMatch(/^ {2}workflow_call:$/m);
    const fork = readFileSync(new URL('../../../.github/workflows/ci-fork.yml', import.meta.url), 'utf8');
    expect(fork).toMatch(/^on:\n {2}pull_request:\n/m);
    expect(fork).toMatch(/^permissions:\n {2}contents: read$/m);
    expect(fork).toContain(
      '    name: Fork CI\n    if: ${{ github.event.pull_request.head.repo.full_name != github.repository }}\n    uses: ./.github/workflows/ci.yml\n',
    );
  });

  // ATM-1008: each job warns when it went over its 10-minute budget, timed from its first step to its last; the steps
  // are written once, as YAML anchors, and named in every other job
  it('every job but the gate starts its clock first and checks its budget last, whatever happened', () => {
    for (const job of jobs.filter((j) => !j.startsWith('ci-passed:'))) {
      const id = job.split(':')[0];
      const steps = [...job.slice(job.indexOf('\n    steps:\n')).matchAll(/^ {6}- (.*)$/gm)].map((m) => m[1]);
      expect(steps[0], id).toMatch(/^[&*]clock$/);
      expect(steps.at(-1), id).toMatch(/^[&*]budget$/);
    }
    expect(workflow.match(/^ {6}- &clock$/gm)).toHaveLength(1);
    expect(workflow.match(/^ {6}- &budget$/gm)).toHaveLength(1);
    const budget = workflow.slice(workflow.indexOf('- &budget'));
    expect(budget).toMatch(/^ {8}if: \$\{\{ always\(\) \}\}$/m);
    expect(budget).toContain('over=$(( took - 600 ))');
    expect(budget).toContain('::warning title=Over the 10-minute budget::');
  });

  const SHARD_IN_NAME = "${{ matrix.shard && format(' {0}', matrix.shard) || '' }}";
  /** A matrix's entries (`- { platform: Windows, os: windows-2025, shard: 1/2 }`), each its keys and values */
  const matrixEntries = (job: string) =>
    [...job.matchAll(/^ +- \{ (.+) \}$/gm)].map(
      (m) => Object.fromEntries(m[1].split(', ').map((pair) => pair.split(': '))) as Record<string, string>,
    );
  /** Each job's name, a matrix's expanded by its entries' `platform` and `shard` */
  const jobNames = workflow
    .split(/^ {2}(?=[\w-]+:\n)/m)
    .slice(1)
    .flatMap((job) => {
      const name = /^ {4}name: (.+)$/m.exec(job)?.[1];
      if (!name) return [];
      if (!name.includes('${{ matrix.platform }}')) return [name];
      return matrixEntries(job).map((entry) =>
        name
          .replace('${{ matrix.platform }}', entry.platform)
          .replace(SHARD_IN_NAME, entry.shard ? ` ${entry.shard}` : ''),
      );
    });
  /** A Rust job's names on a platform: the job's, or one per shard where it is split (ATM-1004) */
  const onPlatform = (job: string, platform: string) => {
    const shards = jobNames.filter((n) => n.startsWith(`${job} (${platform} `));
    return shards.length ? shards : [`${job} (${platform})`];
  };

  it('the jobs are named by platform, not by runner image', () => {
    const platforms = ['Linux', 'macOS', 'Windows'];
    const rust = ['Rust build', 'Clippy', 'Rust tests', 'CLI suite'].flatMap((job) =>
      platforms.flatMap((platform) => onPlatform(job, platform)),
    );
    expect(jobNames).toEqual(expect.arrayContaining([...rust, 'cargo-deny']));
  });

  // A shard left out of the matrix is a share of the suite's files that never runs, and nothing would fail (ATM-1004)
  it('a split job lists every one of its shards, N/M from 1 to M, and passes its shard to the suite', () => {
    const cli = workflow.split(/^ {2}(?=[\w-]+:\n)/m).find((job) => job.startsWith('cli-suite:'))!;
    expect(cli).toContain(`name: CLI suite (\${{ matrix.platform }}${SHARD_IN_NAME})`);
    expect(cli).toContain(
      "run: node tests/scripts/run.mjs ${{ matrix.shard && format('--shard={0}', matrix.shard) || '' }}",
    );
    const byPlatform = new Map<string, string[]>();
    for (const { platform, shard } of matrixEntries(cli))
      if (shard) byPlatform.set(platform, [...(byPlatform.get(platform) ?? []), shard]);
    expect(byPlatform.size).toBeGreaterThan(0);
    for (const [platform, shards] of byPlatform) {
      const count = Number(shards[0].split('/')[1]);
      expect(shards.sort(), platform).toEqual(Array.from({ length: count }, (_, i) => `${i + 1}/${count}`));
    }
  });
});

// The release workflows (T-452): read-only like CI, but for the one job that drafts the release, which builds nothing
describe('release workflows (I18, I19; T-452)', () => {
  const read = (name: string) => readFileSync(new URL(`../../../.github/workflows/${name}`, import.meta.url), 'utf8');
  const release = read('release.yml');
  const homebrew = read('homebrew.yml');

  it('atm.exe links the VC runtime in, as the app does, and nothing asks for +crt-static (ATM-1023)', () => {
    // Without it, atm.exe needs the Visual C++ redistributable and exits with 0xC0000135 on a clean Windows
    const repo = (path: string) => readFileSync(new URL(`../../../${path}`, import.meta.url), 'utf8');
    expect(repo('crates/atm-cli/build.rs')).toMatch(/^fn main\(\) \{\n {4}static_vcruntime::metabuild\(\);$/m);
    expect(repo('crates/atm-cli/Cargo.toml')).toMatch(
      /^\[build-dependencies\]\n(#.*\n)*static_vcruntime\.workspace = true$/m,
    );
    // +crt-static links the UCRT statically, and with static_vcruntime's flags (the app's, through tauri-build) the
    // app then links no UCRT at all: none in the builds
    const scripts = readFileSync(new URL('../../package.json', import.meta.url), 'utf8');
    for (const text of [workflow, release, scripts, repo('Makefile.toml')]) expect(text).not.toMatch(/crt-static/);
  });

  it('the token is read-only, and only the job that drafts the release can write (its contents)', () => {
    for (const w of [release, homebrew]) expect(w).toMatch(/^permissions:\n {2}contents: read$/m);
    const grants = release.split('\n').filter((line) => /^\s+contents: write$/.test(line));
    expect(grants).toHaveLength(1);
    const job = release.slice(release.indexOf('\n  release:'));
    expect(job).toMatch(/^ {4}permissions:\n {6}contents: write$/m);
    expect(job).not.toMatch(/cargo |run: sh |npm |pnpm /);
    expect(homebrew).not.toMatch(/contents: write/);
  });

  it('every action is pinned to a full commit SHA, and every checkout drops its credentials', () => {
    for (const w of [release, homebrew]) {
      const lines = w.split('\n');
      const uses = lines.filter((line) => /^\s*-?\s*uses:/.test(line));
      expect(uses.length).toBeGreaterThan(0);
      for (const line of uses) expect(line).toMatch(/uses: [\w.-]+\/[\w.-]+@[0-9a-f]{40} # v\d+/);
      lines.forEach((line, i) => {
        if (/uses: actions\/checkout@/.test(line))
          expect(lines.slice(i + 1, i + 3).join('\n')).toMatch(/persist-credentials: false/);
      });
    }
  });

  it('the release builds from nothing: no cache (ATM-487)', () => {
    for (const w of [release, homebrew]) expect(w).not.toMatch(/rust-cache|actions\/cache/);
  });

  it('releases come from v* tags only, and the formula from published releases', () => {
    expect(release).toMatch(/^on:\n {2}push:\n {4}tags: \["v\*"\]$/m);
    expect(homebrew).toMatch(/^on:\n {2}release:\n {4}types: \[published\]$/m);
  });

  // The tag is a plain `git tag` (ATM-705): the release checks it before building
  it('builds only once the tag is checked: the version Cargo.toml has, on a commit on main', () => {
    const job = (name: string) => release.split(/^ {2}(?=[\w-]+:\n)/m).find((j) => j.startsWith(`${name}:`)) ?? '';
    const tag = job('tag');
    expect(tag).toMatch(/fetch-depth: 0/);
    expect(tag).toMatch(/grep -qx "version = \\"\$version\\"" Cargo\.toml/);
    expect(tag).toMatch(/git merge-base --is-ancestor "\$GITHUB_SHA" origin\/main/);
    for (const name of ['build', 'app-macos', 'app-windows']) expect(job(name)).toMatch(/^ {4}needs: tag$/m);
    expect(job('updater-manifest')).toMatch(/^ {4}needs: \[app-macos, app-windows\]$/m);
    expect(job('release')).toMatch(/^ {4}needs: \[build, app-macos, app-windows, updater-manifest\]$/m);
  });

  // ATM-661 (audit A1, A5, A11): the signing and deploy secrets are kept from everything that compiles
  const workflows = { 'release.yml': release, 'homebrew.yml': homebrew, 'skills.yml': read('skills.yml') };
  const jobsOf = (w: string) =>
    w
      .slice(w.indexOf('\njobs:\n'))
      .split(/^ {2}(?=[\w-]+:\n)/m)
      .slice(1);
  const stepsOf = (job: string) => job.split(/^ {6}- /m).slice(1);
  const compiles = (step: string) => /cargo build|--no-bundle/.test(step);

  for (const [name, w] of Object.entries(workflows)) {
    it(`${name}: a step with a secret comes after every step that compiles, and compiles nothing itself`, () => {
      for (const job of jobsOf(w)) {
        const steps = stepsOf(job);
        const secret = steps.findIndex((s) => /secrets\./.test(s));
        if (secret < 0) continue;
        const lastCompile = steps.reduce((last, s, i) => (compiles(s) ? i : last), -1);
        expect(lastCompile, job.split('\n')[0]).toBeLessThan(secret);
        for (const step of steps.filter((s) => /secrets\./.test(s))) expect(step).not.toMatch(/cargo build/);
      }
    });

    it(`${name}: every job with a secret is in the release environment (v* tags only)`, () => {
      const holding = jobsOf(w).filter((job) => /secrets\./.test(job));
      expect(holding.length).toBeGreaterThan(0);
      for (const job of holding) expect(job, job.split('\n')[0]).toMatch(/^ {4}environment: release$/m);
    });

    it(`${name}: every runner is pinned by version, never a -latest label`, () => {
      const runners = w.split('\n').filter((line) => /runs-on:|\bos: /.test(line));
      expect(runners.length).toBeGreaterThan(0);
      for (const line of runners) expect(line).not.toMatch(/-latest/);
    });
  }

  // Each app job, with what its bundle command names (the macOS app's universal target, Windows' installer: ATM-1011)
  const appJobs = [
    ['app-macos', '--target universal-apple-darwin'],
    ['app-windows', '--bundles nsis'],
  ] as const;

  for (const [name, bundle] of appJobs) {
    it(`${name}: the app compiles with no secret before it is bundled and signed`, () => {
      const app = jobsOf(release).find((j) => j.startsWith(`${name}:`))!;
      const steps = stepsOf(app);
      const compile = steps.findIndex((s) => s.includes(`app:bundle ${bundle} --no-bundle`));
      const sign = steps.findIndex((s) => s.includes(`app:bundle ${bundle} 2>&1`));
      expect(compile).toBeGreaterThan(0);
      expect(steps[compile]).not.toMatch(/env:/);
      expect(sign).toBeGreaterThan(compile);
    });

    // ATM-749: the first compile of a fresh checkout leaves atm-app dirty once (its generated permissions are newer
    // than its build script's run), so one pass wasn't enough and the signing step compiled it with the secrets
    it(`${name}: the no-secrets step compiles until a pass compiles nothing, and the signing step fails if anything compiles`, () => {
      const app = jobsOf(release).find((j) => j.startsWith(`${name}:`))!;
      const steps = stepsOf(app);
      const compile = steps.find((s) => /--no-bundle/.test(s))!;
      expect(compile).toMatch(/set -o pipefail/);
      expect(compile).toMatch(/for pass in 1 2 3; do/);
      expect(compile).toMatch(/--no-bundle 2>&1 \| tee "\$RUNNER_TEMP\/compile\.log"/);
      expect(compile).toMatch(/grep -q 'Compiling ' "\$RUNNER_TEMP\/compile\.log" \|\| exit 0\n {10}done/);
      expect(compile).toMatch(/exit 1$/m);
      const sign = steps.find((s) => /secrets\.TAURI_SIGNING_PRIVATE_KEY/.test(s))!;
      expect(sign).toMatch(/set -o pipefail/);
      expect(sign).toContain(`app:bundle ${bundle} 2>&1 | tee "$RUNNER_TEMP/bundle.log"`);
      expect(sign).toMatch(/if grep -q 'Compiling ' "\$RUNNER_TEMP\/bundle\.log"; then\n(.*\n){0,3} {12}exit 1/);
    });
  }

  // ATM-1006: the release's builds timed on a branch, with nothing of the release's secrets in reach, and no drift
  describe('the release dry run', () => {
    const dry = read('release-dry-run.yml');
    /** A step's text without its comment and blank lines */
    const bare = (step: string) =>
      step
        .split('\n')
        .filter((line) => line.trim() !== '' && !line.trim().startsWith('#'))
        .join('\n');
    const jobOf = (w: string, name: string) => jobsOf(w).find((j) => j.startsWith(`${name}:`)) ?? '';

    it('is dispatched only, read-only, in no environment, with no secret, and signs, uploads or drafts nothing', () => {
      expect(dry).toMatch(/^on:\n {2}workflow_dispatch:\n\n/m);
      expect(dry).toMatch(/^permissions:\n {2}contents: read$/m);
      expect(dry).not.toMatch(
        /secrets\.|environment:|contents: write|upload-artifact|gh release|keychain-macos|sign-macos|notarize-dmg/,
      );
      // The app is only compiled, never bundled: bundling is where the release signs
      for (const line of dry.split('\n').filter((l) => l.includes('app:bundle'))) expect(line).toContain('--no-bundle');
    });

    it('pins its actions and runners, and drops its checkouts’ credentials', () => {
      const lines = dry.split('\n');
      for (const line of lines.filter((l) => /^\s*-?\s*uses:/.test(l)))
        expect(line).toMatch(/uses: [\w.-]+\/[\w.-]+@[0-9a-f]{40} # v\d+/);
      lines.forEach((line, i) => {
        if (/uses: actions\/checkout@/.test(line))
          expect(lines.slice(i + 1, i + 3).join('\n')).toMatch(/persist-credentials: false/);
      });
      for (const line of lines.filter((l) => /runs-on:|\bos: /.test(l))) expect(line).not.toMatch(/-latest/);
    });

    // Its times are the release's only while it builds what the release builds, as the release builds it
    it('each job’s steps are release.yml’s, word for word, up to its last compile, on the same platforms', () => {
      for (const name of ['build', 'app-macos', 'app-windows']) {
        const steps = stepsOf(jobOf(release, name)).map(bare);
        const lastCompile = steps.reduce((last, s, i) => (compiles(s) ? i : last), -1);
        expect(lastCompile, name).toBeGreaterThan(0);
        expect(stepsOf(jobOf(dry, name)).map(bare), name).toEqual(steps.slice(0, lastCompile + 1));
        const platforms = (w: string) =>
          [...jobOf(w, name).matchAll(/^ +(- \{ os: .+\}|runs-on: .+)$/gm)].map((m) => m[1]);
        expect(platforms(dry), name).toEqual(platforms(release));
      }
      expect(jobsOf(dry).map((j) => j.split(':')[0])).toEqual(['build', 'app-macos', 'app-windows']);
    });
  });

  // ATM-1011: Check for Updates works on every platform the app ships on, from one manifest written with no secret
  it('the update manifest names both apps, and is written by a read-only job with no secret', () => {
    const manifest = jobsOf(release).find((j) => j.startsWith('updater-manifest:'))!;
    expect(manifest).not.toMatch(/secrets\.|environment:|permissions:/);
    expect(manifest).toMatch(/pattern: app-\*/);
    expect(manifest).toContain(
      'node packaging/updater-manifest.mjs "${GITHUB_REF_NAME#v}" WHATS-NEW.md apps > dist/latest.json',
    );
    for (const [name] of appJobs) {
      const app = jobsOf(release).find((j) => j.startsWith(`${name}:`))!;
      expect(app, name).toMatch(/\.sig" "dist\/atm-app-\$version-[\w.-]+\.sig"$/m);
      expect(app, name).not.toMatch(/updater-manifest\.mjs/);
    }
  });

  // ATM-1011: the Windows installer is the user's own (no administrator), puts atm on their PATH, and stops a running
  // `atm service` before it writes or deletes atm.exe (Windows keeps a running program's file: an update reported
  // success with the old atm.exe left, an uninstall left the folder)
  it('the Windows installer stops atm service, then puts atm on the PATH, and takes both back', () => {
    const app = (path: string) => readFileSync(new URL(`../../../app/src-tauri/${path}`, import.meta.url), 'utf8');
    const nsis = JSON.parse(app('tauri.release.conf.json')).bundle.windows.nsis;
    expect(nsis).toEqual({ installMode: 'currentUser', installerHooks: 'windows/installer-hooks.nsh' });
    const hooks = app('windows/installer-hooks.nsh');
    const hook = (name: string) => hooks.match(new RegExp(`!macro ${name}\\n([\\s\\S]*?)!macroend`))?.[1].trim();
    expect(hook('NSIS_HOOK_PREINSTALL')).toBe('!insertmacro ATM_STOP_SERVICE');
    expect(hook('NSIS_HOOK_PREUNINSTALL')).toBe('!insertmacro ATM_STOP_SERVICE');
    expect(hook('NSIS_HOOK_POSTINSTALL')).toBe('!insertmacro ATM_USER_PATH add');
    expect(hook('NSIS_HOOK_POSTUNINSTALL')).toBe('!insertmacro ATM_USER_PATH remove');
    expect(hooks).toContain('nsExec::ExecToLog `"$INSTDIR\\atm.exe" service stop`');
  });

  // ATM-578: glibc 2.31 is atm's floor on Linux. The release's Linux builds, CI's e2e binary and build:atm-linux (the
  // screenshots' atm) are built in one image, Debian 11's, pinned by digest, whatever the runner's Ubuntu
  it('every Linux build runs in the one pinned Debian 11 image (glibc 2.31)', () => {
    const image = /rust:1-bullseye@sha256:[0-9a-f]{64}/;
    const pinned = (text: string) => [...text.matchAll(new RegExp(image, 'g'))].map((m) => m[0]);
    const releaseImages = [...release.matchAll(/target: ([\w-]+linux-gnu), container: "([^"]+)"/g)];
    expect(releaseImages.map((m) => m[1])).toEqual(['x86_64-unknown-linux-gnu', 'aarch64-unknown-linux-gnu']);
    const build = jobsOf(release).find((j) => j.startsWith('build:'))!;
    expect(build).toMatch(/^ {4}container: \$\{\{ matrix\.container \}\}$/m);
    const ciJob = workflow.slice(workflow.indexOf('\n  atm-linux:'), workflow.indexOf('\n  e2e:'));
    const script = JSON.parse(read('../../dashboard/package.json')).scripts['build:atm-linux'] as string;
    const all = [...releaseImages.map((m) => m[2]), ...pinned(ciJob), ...pinned(script)];
    expect(all).toHaveLength(4);
    for (const one of all) expect(one).toMatch(image);
    expect(new Set(all).size).toBe(1);
    expect(release + ciJob).not.toMatch(/ubuntu-22\.04/);
  });
});

// ATM-1162: the Docker scripts' containers run as root on the mounted checkout, so on Linux what they wrote there was
// root's, and the user's own builds and Playwright runs failed on it. Each runs its command through
// build/in-container.sh, which gives it back to the user (HOST_ID) however the command ended
describe('the Docker scripts give back what they write in the checkout', () => {
  const read = (path: string) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8');
  const scripts = JSON.parse(read('package.json')).scripts as Record<string, string>;
  const docker = Object.entries(scripts).filter(([, script]) => script.includes('docker run'));

  it('each runs its command through in-container.sh, given the user’s ids', () => {
    expect(docker.map(([name]) => name).sort()).toEqual([
      'build:atm-linux',
      'test:e2e:visual',
      'test:e2e:visual:update',
    ]);
    for (const [name, script] of docker) {
      expect(script, name).toContain('-e HOST_ID="$(id -u):$(id -g)"');
      expect(script, name).toMatch(/@sha256:[0-9a-f]{64} sh (dashboard\/)?build\/in-container\.sh /);
    }
  });

  it('in-container.sh gives back whatever the outcome, and keeps the command’s exit code', () => {
    const sh = read('build/in-container.sh');
    expect(sh).toMatch(/^"\$@"\ncode=\$\?$/m);
    expect(sh).toContain('-user 0 -exec chown -h "$HOST_ID" {} +');
    expect(sh).toContain('find /repo/target/linux');
    expect(sh.trimEnd().endsWith('exit "$code"')).toBe(true);
  });
});

describe('Dependabot (I19, T-275)', () => {
  const config = readFileSync(new URL('../../../.github/dependabot.yml', import.meta.url), 'utf8');
  // Each `- package-ecosystem:` entry, as text
  const ecosystems = config.split(/^ {2}- package-ecosystem: /m).slice(1);

  it('watches the actions, the dashboard npm packages and atm’s crates (ATM-678), weekly', () => {
    expect(ecosystems.map((e) => e.split('\n')[0])).toEqual(['github-actions', 'npm', 'cargo']);
    for (const e of ecosystems) expect(e).toMatch(/interval: weekly/);
  });

  it("groups each ecosystem's updates into one PR (npm and cargo: minor and patch; a major gets its own)", () => {
    const [actions, npm, cargo] = ecosystems;
    expect(actions).toMatch(/groups:\n {6}actions:\n {8}patterns: \['\*'\]/);
    expect(actions).not.toMatch(/update-types/);
    expect(npm).toMatch(/groups:\n {6}npm:\n {8}patterns: \['\*'\]\n {8}update-types: \[minor, patch\]/);
    expect(cargo).toMatch(/directory: \/\n/);
    expect(cargo).toMatch(/groups:\n {6}cargo:\n {8}patterns: \['\*'\]\n {8}update-types: \[minor, patch\]/);
  });
});

// ATM-678 (audit A12): the workflows that push with a deploy key run on a release's tag only, its own commit
// checked out, and trust github.com's published host keys and no other
describe('the deploy-key pushes (Homebrew, the skills export)', () => {
  const read = (name: string) => readFileSync(new URL(`../../../.github/workflows/${name}`, import.meta.url), 'utf8');
  const pushes = { 'homebrew.yml': read('homebrew.yml'), 'skills.yml': read('skills.yml') };

  for (const [name, w] of Object.entries(pushes)) {
    it(`${name}: refuses anything but a v<MAJOR>.<MINOR>.<PATCH> tag before anything else, and checks the tag out`, () => {
      const steps = w.slice(w.indexOf('    steps:'));
      expect(steps.indexOf("The tag is a release's")).toBeGreaterThan(0);
      expect(steps.indexOf("The tag is a release's")).toBeLessThan(steps.indexOf('uses: actions/checkout@'));
      expect(steps).toMatch(/case "\$TAG" in\n {12}v\[0-9\]\*\.\[0-9\]\*\.\[0-9\]\*\) ;;\n {12}\*\) .*exit 1 ;;/);
      expect(steps).toMatch(/ref: \$\{\{ github\.event\.release\.tag_name \|\| inputs\.tag \}\}/);
    });

    it(`${name}: ssh trusts the pinned host keys only, never a new one`, () => {
      expect(w).not.toMatch(/accept-new|StrictHostKeyChecking=no/);
      expect(w).toMatch(/-o UserKnownHostsFile=\$RUNNER_TEMP\/known_hosts -o StrictHostKeyChecking=yes"/);
      expect(w).toMatch(/printf '%s' "\$GITHUB_HOST_KEYS" > "\$RUNNER_TEMP\/known_hosts"/);
      const keys = w.split('\n').filter((line) => /^ {8}github\.com /.test(line));
      expect(keys.map((k) => k.trim().split(' ')[1])).toEqual(['ssh-ed25519', 'ecdsa-sha2-nistp256', 'ssh-rsa']);
      expect(keys[0]).toContain('AAAAC3NzaC1lZDI1NTE5AAAAIOMqqnkVzrm0SdG6UOoqKLsabgH5C9okWi0dh2l9GKJl');
    });
  }

  it('both pin the same keys', () => {
    const keys = (w: string) => w.split('\n').filter((line) => /^ {8}github\.com /.test(line));
    expect(keys(pushes['skills.yml'])).toEqual(keys(pushes['homebrew.yml']));
  });
});

// ATM-678 (audit A11): the sandbox's images are pinned by digest, like CI's
describe('the agent sandbox’s images', () => {
  const read = (path: string) => readFileSync(new URL(`../../../tests/sandbox/${path}`, import.meta.url), 'utf8');

  it('the proxy and the agent’s base image are pinned by digest', () => {
    expect(read('compose.yaml')).toMatch(/^ {4}image: ubuntu\/squid:[\w.-]+@sha256:[0-9a-f]{64}$/m);
    expect(read('Dockerfile')).toMatch(/^FROM node:[\w.-]+@sha256:[0-9a-f]{64}$/m);
  });
});
