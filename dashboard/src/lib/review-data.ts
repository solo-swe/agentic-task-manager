import {
  type Fetch,
  annotationsUrl,
  browserFetch,
  request,
  reviewFilesUrl,
  reviewUrl,
  reviewsUrl,
  unsavedLiveUrl,
  v1FileUrl,
} from './api/http';
import { loadDocument } from './documents';
import type { DocumentSource } from './documents/source';
import { readStored, writeStored } from './prefs';
import { viewedKey } from './reviews/page';
import type { LineAnnotations, ReviewFiles, ReviewList, ReviewPage, ViewFile } from '$generated/api';
import type { ListQuery } from './reviews/types';

async function getJson<T>(url: string, fetchFn: Fetch): Promise<T> {
  const answer = await request<T>(url, { cache: 'no-store' }, fetchFn);
  if (!answer.ok) throw new Error(answer.message);
  if (answer.unchanged) throw new Error('HTTP 304');
  return answer.body;
}

/** Project `project`'s reviews the query keeps */
export function loadReviews(project: string, query: ListQuery, fetchFn: Fetch = browserFetch): Promise<ReviewList> {
  return getJson(reviewsUrl(project, query), fetchFn);
}

/** How often a live review's page is asked for again while it is shown, so it follows the working copy (ATM-576,
 * §3.5: a change shows within a second or two) */
export const LIVE_MS = 2000;

let tagged: { url: string; tag: string; page: ReviewPage } | null = null;

let early: { url: string; answer: Promise<ReviewPage> } | null = null;

/** Ask for a review's page now, from the page's address, before the project list answers: the first
 * `loadReview` of the same view takes this answer rather than asking again */
export function askReviewEarly(
  project: string,
  review: string,
  round: number | null,
  against: number | null,
  fetchFn: Fetch = browserFetch,
) {
  const url = reviewUrl(project, review, round, against);
  const answer = loadPage(url, fetchFn);
  answer.catch(() => {});
  early = { url, answer };
}

/** A review's page for one view */
export async function loadReview(
  project: string,
  review: string,
  round: number | null,
  against: number | null,
  fetchFn: Fetch = browserFetch,
): Promise<ReviewPage> {
  const url = reviewUrl(project, review, round, against);
  const asked = early?.url === url ? early : null;
  early = null;
  return asked ? asked.answer : loadPage(url, fetchFn);
}

/** An unsaved live view's page (ATM-628): the working copy against `base` (else `HEAD`), nothing stored; tagged as a
 * live review's page is, so following it costs a 304 while the working copy is the same */
export function loadUnsavedLive(
  project: string,
  base: string | null,
  fetchFn: Fetch = browserFetch,
): Promise<ReviewPage> {
  return loadPage(unsavedLiveUrl(project, base), fetchFn);
}

/** How many paths one ask for a review's files names, the server's limit (atm-lib's `MAX_ASKED_FILES`) */
export const ASKED_FILES_CAP = 200;

/** The patches of `files` of a review's view (round, against), which its page's first answer left out: asked a few at
 * a time, each renamed file by its path and its old one, so git still sees the rename */
export async function loadReviewFiles(
  project: string,
  review: string,
  round: number | null,
  against: number | null,
  files: readonly ViewFile[],
  fetchFn: Fetch = browserFetch,
): Promise<ViewFile[]> {
  const asks: string[][] = [[]];
  for (const file of files) {
    const paths = file.old_path !== file.path ? [file.path, file.old_path] : [file.path];
    if (asks[asks.length - 1].length + paths.length > ASKED_FILES_CAP) asks.push([]);
    asks[asks.length - 1].push(...paths);
  }
  const answers = await Promise.all(
    asks
      .filter((paths) => paths.length)
      .map((paths) => getJson<ReviewFiles>(reviewFilesUrl(project, review, round, against, paths), fetchFn)),
  );
  return answers.flatMap((a) => a.files);
}

/** `page` with the patches of `loaded` in its files: each in place of the file of its path and change, so a patch
 * asked for before the round changed is never shown for it */
export function withPatches(page: ReviewPage, loaded: readonly ViewFile[]): ReviewPage {
  const byPath = new Map(loaded.map((f) => [f.path, f]));
  let changed = false;
  const files = page.view.files.map((f) => {
    const found = byPath.get(f.path);
    if (f.patch !== null || !found || found.change !== f.change || found.patch === null) return f;
    changed = true;
    return { ...f, patch: found.patch, review_lines: found.review_lines ?? f.review_lines };
  });
  return changed ? { ...page, view: { ...page.view, files } } : page;
}

async function loadPage(url: string, fetchFn: Fetch): Promise<ReviewPage> {
  const kept = tagged?.url === url ? tagged : null;
  const answer = await request<ReviewPage>(url, { cache: 'no-store', since: kept?.tag }, fetchFn);
  if (!answer.ok) throw new Error(answer.message);
  if (answer.unchanged) {
    if (kept) return kept.page;
    throw new Error('HTTP 304');
  }
  const tag = answer.etag;
  tagged = tag ? { url, tag, page: answer.body } : tagged?.url === url ? null : tagged;
  return answer.body;
}

const sources = new WeakMap<Fetch, Map<string, DocumentSource>>();
/** At most this many sides are kept per client; the oldest go first */
export const SOURCES_CAP = 64;

/** How many sides are asked for at once (ATM-587, measured on CompMD's CR-1: scrolled to its end, the 160 sides of the
 * files passed were asked for at once, so the last file's waited behind all of them, in the browser's queue, almost
 * 2 s). The rest wait, the one asked for last first: the one nearest where the reader is now. */
export const LOADS_AT_ONCE = 4;
const queued: (() => void)[] = [];
let loading = 0;

function inTurn<T>(load: () => Promise<T>): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const go = () => {
      loading += 1;
      load()
        .then(resolve, reject)
        .finally(() => {
          loading -= 1;
          queued.pop()?.();
        });
    };
    if (loading < LOADS_AT_ONCE) go();
    else queued.push(go);
  });
}

/** For tests: how many sides are being asked for, and how many wait */
export function sideLoads(): { loading: number; waiting: number } {
  return { loading, waiting: queued.length };
}

/** A round's side: the project's files as commit or tree `revision` has them; never changing, so each file is loaded
 * once (a failed load is asked again next time), LOADS_AT_ONCE at a time. `held`: the tree holds only these files (a
 * files round's, ATM-1105), so a document's other files (its images, data files and imports) are the working copy's */
export function revisionDocuments(
  project: string,
  revision: string,
  fetchFn: Fetch = browserFetch,
  held?: readonly string[],
): DocumentSource {
  const id = `${project}@${revision}${held ? '+' : ''}`;
  const at = (path: string) => (!held || held.includes(path) ? revision : undefined);
  let made = sources.get(fetchFn);
  if (!made) sources.set(fetchFn, (made = new Map()));
  const known = made.get(id);
  if (known) return known;
  const files = new Map<string, ReturnType<typeof loadDocument>>();
  const source: DocumentSource = {
    id,
    load: (path) => {
      let loading = files.get(path);
      if (!loading) {
        loading = inTurn(() => loadDocument(project, path, fetchFn, undefined, at(path)));
        files.set(path, loading);
        loading.then(
          (result) => 'error' in result && files.delete(path),
          () => files.delete(path),
        );
      }
      return loading;
    },
    imageUrl: (path) => v1FileUrl(project, path, at(path)),
    repositoryLink: () => null,
  };
  made.set(id, source);
  if (made.size > SOURCES_CAP) made.delete(made.keys().next().value!);
  return source;
}

const annotated = new Map<string, { at: number; answer: Promise<LineAnnotations | null> }>();
/** At most this many lines' answers are kept; the oldest go first */
export const ANNOTATIONS_CAP = 500;
/** How long the working copy's answer for a line is kept */
export const WORKING_ANNOTATION_MS = 5000;

/** What is behind line `line` of `path` in project `project`, as commit `at` has the file (the working copy's when
 * null), in full; null when atm can't say (the line isn't in git, the read failed) */
export function loadLineAnnotations(
  project: string,
  path: string,
  at: string | null,
  line: number,
  fetchFn: Fetch = browserFetch,
  now: () => number = Date.now,
): Promise<LineAnnotations | null> {
  const url = annotationsUrl(project, path, at, String(line));
  const kept = annotated.get(url);
  if (kept && (at || now() - kept.at < WORKING_ANNOTATION_MS)) return kept.answer;
  const answer = getJson<LineAnnotations>(url, fetchFn).catch(() => null);
  annotated.delete(url);
  annotated.set(url, { at: now(), answer });
  if (annotated.size > ANNOTATIONS_CAP) annotated.delete(annotated.keys().next().value!);
  void answer.then((a) => a === null && annotated.get(url)?.answer === answer && annotated.delete(url));
  return answer;
}

/** Where the ticks are kept in this browser */
export const VIEWED_KEY = 'atm-review-viewed';
/** At most this many ticks are kept; the oldest go first */
export const VIEWED_CAP = 5000;

/** The files ticked as viewed, kept by their keys (`viewedKey`) in the order they were ticked */
export function viewedKeys(): string[] {
  const stored = readStored(VIEWED_KEY).keys;
  return Array.isArray(stored) ? stored.filter((k): k is string => typeof k === 'string') : [];
}

/** Whether `file` of a review's view is ticked */
export function isViewed(
  keys: readonly string[],
  review: string,
  round: number,
  against: number | null,
  file: ViewFile,
) {
  return keys.includes(viewedKey(review, round, against, file));
}

/** `file` ticked or unticked; the keys after */
export function toggleViewed(review: string, round: number, against: number | null, file: ViewFile): string[] {
  const key = viewedKey(review, round, against, file);
  const keys = viewedKeys();
  const next = keys.includes(key) ? keys.filter((k) => k !== key) : [...keys, key].slice(-VIEWED_CAP);
  writeStored(VIEWED_KEY, { keys: next });
  return next;
}
