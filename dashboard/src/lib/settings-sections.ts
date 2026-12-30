import { OVERVIEW_TABS, SETTINGS_SECTIONS, type SettingsSection } from './address';
import { ALL_TAB_FEATURE, PROJECT_TAB_FEATURE, type Feature } from './customization';
import { keyRows } from './key-settings';
import type { ReviewMode } from './review';
import { tabEntry, VIEWS } from './tabs';
import type { IconName } from './ui/Icon.svelte';

export const SECTION_LABELS: Record<SettingsSection, string> = {
  look: 'Look',
  documents: 'Documents',
  tabs: 'Header and tabs',
  sidebar: 'Sidebar',
  features: 'Features',
  keys: 'Keys',
  general: 'General',
  about: 'About',
};

const SECTION_ROWS: Record<SettingsSection, readonly string[]> = {
  look: [
    'Mode',
    'Light',
    'Dark',
    'System',
    'Board',
    'Theme',
    'Colors',
    'Task cards',
    'Chips',
    'Kind',
    'Priority',
    'Labels',
    'Components',
  ],
  documents: ['Document style', 'Text size', 'Font'],
  tabs: [
    'Views',
    'A project',
    'All Projects',
    'Show all',
    'Reset',
    ...VIEWS.map((view) => tabEntry('project', view).label),
    ...OVERVIEW_TABS.map((tab) => tabEntry('all', tab).label),
    'Pills',
    'Activity',
  ],
  sidebar: [
    'Color stripe',
    'Project names',
    'Key',
    'Name',
    'Tabs',
    'Grouped by project',
    'Project in each title',
    'Tab size',
    'Minimal',
    'Card',
  ],
  features: [
    'Sprints',
    'Releases',
    'Components',
    'Code reviews',
    'Review mode for new projects',
    'Live reviews',
    'Inbox',
    'Timeline',
    'Timeline strip',
    'Analysis',
    'Progress',
    'Forecasts',
    'Activity',
    'Projects',
    'Workspaces',
    'Remote projects',
  ],
  keys: ['Shortcuts', 'Keyboard', 'Reset all', ...keyRows(false).map((row) => row.does)],
  general: [
    'Updates',
    'Auto-refresh',
    'Notifications',
    'What needs you',
    'Tasks in review',
    'Code reviews needing your input',
    'Blocked tasks',
    'Tasks to be done with you',
    'Active sprint only',
    'The count on the app’s icon',
    'The count on the title bar',
    'The count on a project’s tab',
    'Quick add',
    'Shortcut',
    'Open a review’s About the first time it opens',
  ],
  about: ['Version', 'License', 'Source', 'Author', 'Rendering', 'CompMD'],
};

/** The sections `query` finds, in their order: those whose name or a row's has it (case ignored); all for none */
export function sectionsMatching(query: string): SettingsSection[] {
  const q = query.trim().toLowerCase();
  if (!q) return [...SETTINGS_SECTIONS];
  return SETTINGS_SECTIONS.filter((section) =>
    [SECTION_LABELS[section], ...SECTION_ROWS[section]].some((name) => name.toLowerCase().includes(q)),
  );
}

/** A switch in Features: its feature, its name, what it brings, and whether it is still to come (shown grayed,
 * *soon*). Its icon is its tab's (`featureIcon`); `icon` only for a feature that has no tab */
export interface FeatureRow {
  feature: Feature;
  label: string;
  detail: string;
  icon?: IconName;
  soon?: boolean;
}

/** Something still to come in a group that has no switch yet: its name, what it will bring, its icon */
export interface ComingFeature {
  label: string;
  detail: string;
  icon: IconName;
}

/** A group of Features (§3.4): its name, its icon, what it brings, its own switch (none for Tasks, whose Kanban is
 * always on), its switches and those still to come */
export interface FeatureGroup {
  id: string;
  title: string;
  icon: IconName;
  note: string;
  switch: Feature | null;
  rows: readonly FeatureRow[];
  /** Its choices that aren't features: a switch of the customization's own, under the group's switch */
  options?: readonly FeatureOption[];
  /** The review modes new projects can start with (ATM-1119): Code reviews' choice, under its switch */
  modes?: readonly ReviewModeChoice[];
  coming?: readonly ComingFeature[];
  /** Shown in the app's Settings only: a feature of the app the browser's dashboard doesn't have */
  appOnly?: boolean;
}

/** A review mode a project the user creates can start with, and what it means */
export interface ReviewModeChoice {
  mode: ReviewMode;
  label: string;
  detail: string;
}

/** The review modes new projects can start with (ATM-1119), in the order Settings lists them */
export const NEW_PROJECT_REVIEW_MODES: readonly ReviewModeChoice[] = [
  { mode: 'none', label: 'None', detail: 'A task is done when its work is committed.' },
  { mode: 'async', label: 'Async', detail: 'Reviewed while agents go on with other tasks.' },
  { mode: 'blocker', label: 'Blocker', detail: 'Reviewed before anything goes on.' },
  { mode: 'batch', label: 'Batch', detail: 'Reviewed together in the end-of-sprint review.' },
];

/** A choice in Features that isn't a feature, kept in the customization as a field of its own (the timeline strip) */
export interface FeatureOption {
  option: 'timeline_strip';
  label: string;
  detail: string;
  icon: IconName;
}

/** The Features section's groups, in their order. Sprints, Releases and Forecasts are listed as coming: switching them
 * doesn't take them out of the pages yet (a task of its own) */
export const FEATURE_GROUPS: readonly FeatureGroup[] = [
  {
    id: 'tasks',
    title: 'Tasks',
    icon: 'list-todo',
    note: 'More about each task than its board shows. Its views (Task List, Omniboard, Dependencies…) are in Tabs.',
    switch: null,
    rows: [
      {
        feature: 'sprints',
        label: 'Sprints',
        detail: 'Plan work in sprints: a sprint filter, a sprint chip on cards, sprint markers in Progress.',
        icon: 'refresh-cw',
        soon: true,
      },
      {
        feature: 'releases',
        label: 'Releases',
        detail: 'Gather sprints into releases, with a view of each release and a chip on its tasks.',
        icon: 'git-branch',
        soon: true,
      },
      {
        feature: 'components',
        label: 'Components',
        detail: 'Which part of the project a task touches, as a chip on its card: Look’s task cards show or hide it.',
        icon: 'layout-grid',
      },
    ],
  },
  {
    id: 'reviews',
    title: 'Code reviews',
    icon: 'file-diff',
    note: 'The Review lane and the review links on tasks; a link to a review still opens it when this is off. The Code Reviews tab is in Tabs.',
    switch: 'reviews',
    modes: NEW_PROJECT_REVIEW_MODES,
    rows: [
      {
        feature: 'live_reviews',
        label: 'Live reviews',
        detail:
          'Review an agent’s work while it is being made, before it is committed, and steer it early: Code Reviews gets the button that starts one.',
        icon: 'radio',
      },
    ],
    coming: [
      {
        label: 'Review metrics',
        detail: 'How long reviews take and how many rounds they need, to see where work waits.',
        icon: 'trending-up',
      },
      {
        label: 'Agent reviews',
        detail: 'An agent reviews the work first, so what reaches you has had a first look.',
        icon: 'bot',
      },
    ],
  },
  {
    id: 'inbox',
    title: 'Inbox',
    icon: 'inbox',
    note: 'Jot down ideas for later, a line each; an agent sorts them into tasks with you. The sidebar counts the questions waiting there, and Tabs can show its tab.',
    switch: 'inbox',
    rows: [],
  },
  {
    id: 'timeline',
    title: 'Timeline',
    icon: 'calendar',
    note: 'The work on one time axis: a project’s sprints, releases, tasks started and done, reviews and inbox in its Timeline tab, and every project’s in All Projects’ (Tabs shows them).',
    switch: 'timeline',
    rows: [],
    options: [
      {
        option: 'timeline_strip',
        label: 'Timeline strip on Overview',
        detail:
          'The last two weeks on All Projects’ Overview: each project’s sprints, releases, and the tasks started and done each day.',
        icon: 'move-horizontal',
      },
    ],
  },
  {
    id: 'analysis',
    title: 'Analysis',
    icon: 'trending-up',
    note: 'How the work is going, in a tab and in the header’s pills.',
    switch: 'analysis',
    rows: [
      {
        feature: 'progress',
        label: 'Progress',
        detail:
          'Each sprint’s progress, a burndown chart and the work left: the header’s Progress pill, and the Progress tab, shown in Tabs.',
      },
      {
        feature: 'forecasts',
        label: 'Forecasts',
        detail: 'When a sprint will likely be done, as lines in Progress and on its pill.',
        icon: 'history',
        soon: true,
      },
      {
        feature: 'activity',
        label: 'Activity',
        detail:
          'Tasks completed over time, as the header’s Activity pill; open it for agents at work and time per task.',
        icon: 'user',
      },
    ],
  },
  {
    id: 'projects',
    title: 'Projects',
    icon: 'folder',
    note: 'Where your projects are and how they are grouped. Every project atm knows is in a workspace, whether or not this is on.',
    switch: null,
    rows: [
      {
        feature: 'workspaces',
        label: 'Workspaces',
        detail:
          'Group projects into workspaces, each with its own projects and tabs, and switch between them: Workspaces… in the ⋯ menu, and in the app its Workspaces menu and the workspaces at the foot of its sidebar.',
        icon: 'layers',
      },
    ],
    coming: [
      {
        label: 'Remote projects',
        detail: 'Projects on another machine or server, shown beside your own.',
        icon: 'globe',
      },
    ],
  },
  {
    id: 'app-tabs',
    title: 'Tabs',
    icon: 'panel-left',
    note: 'How the atm app’s tabs behave.',
    switch: null,
    rows: [
      {
        feature: 'frozen_tabs',
        label: 'Frozen tabs',
        detail:
          'Freeze a tab to keep it as it is: a link followed in it opens in a new tab. A snowflake on each tab and Freeze in its menu.',
        icon: 'snowflake',
      },
    ],
  },
  {
    id: 'app-shell',
    title: 'Zoom shell',
    icon: 'layout-grid',
    note: 'One bar of crumbs, atm › workspace › project › view, under the title bar in place of the sidebar: a crumb opens its level as a page. An experiment.',
    switch: 'zoom_shell',
    appOnly: true,
    rows: [
      {
        feature: 'project_switcher',
        label: 'Project switcher',
        detail:
          'Every project of the workspace over the page’s bottom, numbered, with what needs you in each: a click or its keys open it on the same view.',
        icon: 'layers',
      },
    ],
  },
];

/** The Features groups Settings shows: the app's own only in the app */
export function featureGroupsFor(app: boolean): readonly FeatureGroup[] {
  return FEATURE_GROUPS.filter((group) => app || !group.appOnly);
}

/** A Features row's icon: the icon of the tab it shows (a project's, else All Projects'), the same as in the tab bars;
 * its own for a feature that has no tab */
export function featureIcon(row: FeatureRow): IconName {
  if (row.icon) return row.icon;
  const tab = (Object.keys(PROJECT_TAB_FEATURE) as (keyof typeof PROJECT_TAB_FEATURE)[]).find(
    (t) => PROJECT_TAB_FEATURE[t] === row.feature,
  );
  if (tab) return tabEntry('project', tab).icon;
  const all = (Object.keys(ALL_TAB_FEATURE) as (keyof typeof ALL_TAB_FEATURE)[]).find(
    (t) => ALL_TAB_FEATURE[t] === row.feature,
  );
  if (all) return tabEntry('all', all).icon;
  throw new Error(`Feature ${row.feature} has no tab: give its row an icon`);
}
