// An ID in a route's path (api/http.ts and api/remote.ts build their routes with it)

/** An ID (a workspace's, a project's, a review's) as a segment of an API path. `.` and `..` (and empty) are refused
 * (ATM-676, audit D7): the URL parser works them out, `%2E%2E` too, so `/projects/../reviews` would be another route,
 * and a write would go there */
export function idSegment(id: string): string {
  if (id === '' || id === '.' || id === '..') throw new Error(`${JSON.stringify(id)} isn't an ID`);
  return encodeURIComponent(id);
}
