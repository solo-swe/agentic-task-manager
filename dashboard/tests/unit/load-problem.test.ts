import { describe, expect, it } from 'vitest';
import { loadProblem } from '../../src/lib/load-problem';

describe('what a failed first load says (ATM-1411)', () => {
  it.each([
    ['HTTP 404', 'atm no longer finds this project. It may have been moved or removed from the workspace.'],
    [
      '/api/v1/projects/p1/tasks: HTTP 404',
      'atm no longer finds this project. It may have been moved or removed from the workspace.',
    ],
    ['HTTP 413', 'This project is too large to bring over in one piece.'],
    ['HTTP 500', 'atm ran into a problem reading it.'],
    ['HTTP 502', 'atm ran into a problem reading it.'],
    ['HTTP 403', 'atm could not load it.'],
    ['Unexpected token n in JSON at position 2', 'atm answered with something the page could not read.'],
    ['', 'Something went wrong while loading it.'],
    ['HTTP 4130 is not a status', 'Something went wrong while loading it.'],
  ])('%j: %s', (message, said) => {
    expect(loadProblem(message)).toBe(said);
  });
});
