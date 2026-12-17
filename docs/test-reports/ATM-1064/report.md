# ATM-1064: a remote project's images in the app

Tested on 2026-12-15 in the remote projects harness ([tests/remote-e2e](../../../tests/remote-e2e/README.md)), with
this branch's debug build of atm and the app: `run.mjs --cli-only --keep` added box's `alpha` to the client's default
workspace, then the app was driven through WebKitWebDriver in the client container.

## What was tested

On box, in `alpha`:

- `docs/images.md`, with two images of `docs/logo.png` (512 × 512): one relative to the document (`logo.png`), one
  from the project's root (`/docs/logo.png`);
- task ALPHA-4, whose description shows `docs/logo.png`.

## Before the fix

Opened in the app, both of the document's images kept their API address
(`/api/v1/projects/d23a1c73%40box/files?path=docs%2Flogo.png`) and loaded nothing (natural width 0): only their alt
text showed. The page read them through the app's own `file` command, which answered
`"d23a1c73@box" isn't a project ID`. A remote project's ID is `<id>@<machine>`, and its routes are its machine's to
answer (`api/remote.ts`), but `api/images.ts` skipped the transport that sends them there.

## After the fix

`api/images.ts` reads through `browserFetch`, the app's transport for every other request, so a remote project's
image is fetched from its machine.

| Where | Result |
|---|---|
| `docs/images.md`, the relative image | loads (a `blob:` URL, 512 px wide) |
| `docs/images.md`, the image from the root | loads (512 px wide) |
| ALPHA-4's description | loads (512 px wide) |

![The document, both images showing](01-remote-images.png)

![ALPHA-4, its image showing](02-remote-task-image.png)

A remote project's logo goes through the same function (`imageSource`), so it is fixed by the same change. The
harness's projects have no logo, so it wasn't seen.

## Tests

`tests/unit/images.test.ts` stubs the transport (`browserFetch`) instead of `ipcFetch`, with a case for a remote
project's file.
