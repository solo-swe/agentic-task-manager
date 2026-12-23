// The app-wide dialogs (Connect your agents, Add a machine, the quick add): above every tab and page, so not in the
// address (ATM-697,
// docs/tabs-and-navigation-design.md §4.4, §6.4): opening or closing one is no step in a tab's history. About and Help
// were dialogs too until they became pages (ATM-964, docs/settings-page-design.md); their old address flags (`?about`,
// `?help`) are no longer read.

export const DIALOGS = ['agents', 'add-machine', 'quick-add'] as const;
export type DialogId = (typeof DIALOGS)[number];
