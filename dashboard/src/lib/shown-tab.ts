import { inApp } from './api/http';
import { appTabs } from './app-tabs.svelte';
import { THE_BROWSER_PAGE } from './tab-parked';

/** The tab a page is shown on, to park what it leaves under: the app's active tab, or the browser's page */
export function shownTab(): string {
  return (inApp && appTabs.active) || THE_BROWSER_PAGE;
}
