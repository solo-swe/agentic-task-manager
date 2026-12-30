/** What a failed first load says to the person, in their words (found trying the app, ATM-1411): why the project
 * couldn't be shown, from the loader's error, `HTTP 413` or atm's own message; what atm said stays for Details */
export function loadProblem(message: string): string {
  const status = /\bHTTP (\d{3})\b/.exec(message)?.[1];
  switch (status) {
    case '404':
      return 'atm no longer finds this project. It may have been moved or removed from the workspace.';
    case '413':
      return 'This project is too large to bring over in one piece.';
    case undefined:
      return /json/i.test(message)
        ? 'atm answered with something the page could not read.'
        : 'Something went wrong while loading it.';
    default:
      return status.startsWith('5') ? 'atm ran into a problem reading it.' : 'atm could not load it.';
  }
}
