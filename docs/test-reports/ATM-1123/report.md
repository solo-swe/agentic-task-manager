# ATM-1123: a live review is the working copy against its baseline

Tested on Linux in the built dashboard (Chromium, the e2e fixture playing atm's API), in dark and light.

## The live review's page

No round menu: in its place, what the working copy is compared with (`Working copy against 3f9a1c2`). The
decisions are Submit review (a comment) and Close under More; no Approve, no Request changes.

![The page, light](page-light.png)
![The page, dark](page-dark.png)

## Another baseline

The picker takes a commit or a branch; atm resolves it to its commit. Refused, it says why and keeps what was
typed; taken, it closes and the page is read again against the new baseline. A reader atm doesn't let change it
sees the baseline as text, with nothing to open.

![The picker with a refusal, dark](baseline-picker-dark.png)
![The picker with a refusal, light](baseline-picker-light.png)

## New live review

A title and the commit it is against; no task field.

![The form, light](new-live-form-light.png)
![The form, dark](new-live-form-dark.png)

## Checked

- `atm review live --baseline REV` opens one; `atm review live CR-7 --baseline REV` changes an open live review's
  baseline; `atm review show CR-7 --round 1` prints its working copy against its baseline (CLI suite).
- `PUT …/reviews/<CR>/baseline` and the app's `set_review_baseline`, refused on a review that isn't live (atm-api's
  and the app's tests).
- The reviews e2e specs (128 passed).
