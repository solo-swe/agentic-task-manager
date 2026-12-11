// atm is written in American English (ATM-824): color, behavior, license, center, gray, canceled. This fails on a
// British spelling in what atm ships and shows and in the repository's own text: the dashboard, atm's crates, the app,
// the skills, the docs, the release notes and the tests. Words inside identifiers count too (`hasColour`,
// `no-hardcoded-colours`). A line quoting outside text (a dependency's API, an advisory's title) says so with
// `american-english: keep`; a copy of an outside file as published (CompMD's guide) is skipped. Not checked: the review records and task text under `.agentic-task-manager/` (what people
// wrote), and the frozen pre-port dashboard (`tests/legacy/`).
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const repo = path.resolve(import.meta.dirname, '../../..');

/** Whole words, British (their American forms in comments) */
const WORDS = [
  // color, behavior, license, favor, honor, neighbor
  'colour',
  'colours',
  'coloured',
  'colouring',
  'colourful',
  'behaviour',
  'behaviours',
  'behavioural',
  'licence',
  'licences',
  'favour',
  'favours',
  'favoured',
  'favourite',
  'favourites',
  'honour',
  'honours',
  'honoured',
  'neighbour',
  'neighbours',
  'neighbouring',
  'humour',
  'flavour',
  'labour',
  'endeavour',
  'harbour',
  'rigour',
  // center, meter, fiber, theater
  'centre',
  'centres',
  'centred',
  'centring',
  'metre',
  'metres',
  'litre',
  'fibre',
  'theatre',
  // canceled, traveled, labeled, modeled, signaled
  'cancelled',
  'cancelling',
  'travelled',
  'travelling',
  'labelled',
  'labelling',
  'labeller',
  'relabelled',
  'relabelling',
  'modelled',
  'modelling',
  'signalled',
  'signalling',
  'levelled',
  'fuelled',
  'totalled',
  'marshalled',
  'channelled',
  // gray, catalog, analyze, defense, judgment, artifact
  'grey',
  'greys',
  'greyed',
  'greying',
  'greyish',
  'greyscale',
  'catalogue',
  'catalogues',
  'analyse',
  'analysed',
  'analysing',
  'analyser',
  'paralyse',
  'defence',
  'offence',
  'pretence',
  'judgement',
  'judgements',
  'acknowledgement',
  'ageing',
  'artefact',
  'artefacts',
  'sceptical',
  'learnt',
  'programme',
  'programmes',
  'enrolment',
  'fulfil',
  'fulfilment',
  'instalment',
  'skilful',
  'aluminium',
  'manoeuvre',
  'practise',
  'practised',
];
/** -ise verbs: their stems (organize, recognize, utilize, …); most -ise words are American too, so only these */
const STEMS = [
  'organ',
  'recogn',
  'util',
  'optim',
  'minim',
  'maxim',
  'priorit',
  'summar',
  'normal',
  'initial',
  'serial',
  'deserial',
  'custom',
  'visual',
  'final',
  'categor',
  'synchron',
  'author',
  'sanit',
  'memor',
  'special',
  'standard',
  'local',
  'general',
  'real',
  'critic',
  'emphas',
  'apolog',
  'capital',
  'character',
  'stabil',
  'symbol',
  'neutral',
  'random',
  'central',
  'parameter',
  'internal',
  'harmon',
  'mobil',
  'equal',
  'tokin',
  'modern',
  'regular',
];
const BRITISH = new Set(WORDS);
for (const stem of STEMS)
  for (const end of ['e', 'ed', 'es', 'ing', 'er', 'ers', 'ation', 'ations', 'able'])
    for (const prefix of ['', 'un', 're', 'de', 'pre']) BRITISH.add(`${prefix}${stem}is${end}`);

/** The British words in `line`: each word of it, identifiers split at their humps */
export function britishIn(line: string): string[] {
  if (line.includes('american-english: keep') || /\bcancelled\(\)/.test(line)) return [];
  return (line.match(/[A-Za-z]+/g) ?? [])
    .flatMap((token) => token.split(/(?<=[a-z])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])/))
    .filter((word) => BRITISH.has(word.toLowerCase()));
}

const ROOTS = [
  'dashboard/src',
  'dashboard/build',
  'dashboard/tests',
  'dashboard/scripts',
  'crates',
  'app/src-tauri/src',
  'skills',
  'docs',
  'tests',
  'packaging',
  'branding',
  '.github',
];
const ROOT_FILES = ['README.md', 'AGENTS.md', 'CHANGELOG.md', 'WHATS-NEW.md', 'Cargo.toml', 'deny.toml'];
const TEXT = /\.(ts|js|mjs|svelte|rs|css|html|md|json|toml|ya?ml|sh|txt)$/;
const SKIPPED = [
  'node_modules',
  'legacy',
  '__screenshots__',
  'test-results',
  'target',
  // CompMD's guide for agents, a copy of CompMD's own file as published (outside text)
  'compmd-llms.txt',
  // This file: the words it looks for
  'american-english.test.ts',
];

function filesUnder(dir: string): string[] {
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return [];
  }
  return entries.flatMap((e) => {
    if (SKIPPED.includes(e.name)) return [];
    const full = path.join(dir, e.name);
    if (e.isDirectory()) return filesUnder(full);
    return TEXT.test(e.name) ? [full] : [];
  });
}

describe('American English (ATM-824)', () => {
  it('finds a British word, in a sentence and inside identifiers, in any case', () => {
    expect(britishIn('Pick its colour')).toEqual(['colour']);
    expect(britishIn('const hasColour = isGreyed(LICENCE)')).toEqual(['Colour', 'Greyed', 'LICENCE']);
    expect(britishIn('no-hardcoded-colours, organised, recognising')).toEqual(['colours', 'organised', 'recognising']);
  });

  it('leaves American words alone, and the -ise words that are American too', () => {
    expect(britishIn('color, behavior, license, center, gray, canceled, labeled, organize, analyze')).toEqual([]);
    expect(britishIn('otherwise advise the expertise; a surprise exercise; promise, revise, raise, noise')).toEqual([]);
  });

  it('leaves quoted outside text alone: a line marked as such, GitHub Actions’ cancelled()', () => {
    expect(britishIn('"title": "Colour in X" // american-english: keep')).toEqual([]);
    expect(britishIn("if: ${{ !cancelled() && steps.x.outcome == 'success' }}")).toEqual([]);
  });

  it('no British spelling in atm’s files, nor in their names', () => {
    const files = [
      ...ROOTS.flatMap((root) => filesUnder(path.join(repo, root))),
      ...ROOT_FILES.map((f) => path.join(repo, f)),
    ];
    expect(files.length).toBeGreaterThan(500);
    const found = files.flatMap((file) => {
      const name = path.relative(repo, file);
      const inName = britishIn(path.basename(file)).map((word) => `${name}: its name (${word})`);
      const inText = readFileSync(file, 'utf8')
        .split('\n')
        .flatMap((line, i) => britishIn(line).map((word) => `${name}:${i + 1}: ${word}`));
      return [...inName, ...inText];
    });
    expect(found).toEqual([]);
  });
});
