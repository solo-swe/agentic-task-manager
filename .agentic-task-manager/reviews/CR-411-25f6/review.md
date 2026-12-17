+++
id = "01a2776f-b6ad-7006-9236-27f0f68e25f6"
number = 411
title = "Images from any address show without CompMD asking first"
status = "approved"
tasks = ["ATM-1062"]
author = "claude:04883633"
reviewers = []
created = 2026-12-15T02:02:19Z
updated = 2026-12-15T04:06:42Z
+++

Images from any address now show at once, with nothing asked, as you decided ("1062: a"). That covers task text, documents, reviews, Help and What's new, in the page and the app.

**What to check**
- `dashboard/compmd.config.json`: `"origins": "any"`.
  - `@compmd/vite` gives it to the processor's request as `allowedOrigins` and to the sandbox as `origins.configured`.
  - The dashboard already passes both through whole. Only the `BaseRequest` type names the new field.
  - CompMD has no images-only setting, so a document's remote data loads without a question too: the A you chose.
- `docs/security-architecture.md`:
  - I14 now says images from any origin load without asking.
  - A new entry records the accepted risk: tracking images and remote data. It gives your reason and says what stays guarded: the CSP (no script, frame or connection to another origin), the strict frames, links, imports and packs.
- **Agent-facing text** (a written review, as §3.3 allows for text that only describes rendering):
  - `docs/agent/packs.md`: a card's image no longer "shows only its alt text in task text".
  - `/atm-create-tasks`' *What renders*: "an image from the web shows at once". It used to say the reader is asked.
- **Help:** *Images* is its own line ("from its full address, with nothing to allow first"). It is no longer listed under *As written*.
- **Two e2e tests encoded the old behavior and now test the new one** (rewritten, not turned off):
  - `documents.spec.ts`: ATM-896's question → the image shows at once, with no question.
  - `detail.spec.ts`: task text's image "never requested" → shown, Markdown's and an `<img>`'s.

**Tests**
- `compmd.test.ts`: the request carries `"any"`; the sandbox's options too, in the page and the app.
- `compmd-processor.integration.test.ts`: from `virtual:compmd`, for task text and documents, with the rest of the policy unchanged.
- The two e2e specs above.
- Runs:
  - the full functional e2e suite, 753 passed;
  - timed and WebKit, 75 passed;
  - `pnpm run check`.
  - The screenshot tests run in CI's Docker image.

**Test report:** `docs/test-reports/ATM-1062/report.md`. It has the page's screenshots and the app on Windows (the VM). macOS isn't tested: there's no Mac here (ATM-1059).

**Before merging:** this PR changes a skill and `docs/agent/`. The security checklist asks for the agent sandbox run, which needs your API key.
