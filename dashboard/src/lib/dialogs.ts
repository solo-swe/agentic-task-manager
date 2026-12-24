export const DIALOGS = ['agents', 'add-machine', 'quick-add'] as const;
export type DialogId = (typeof DIALOGS)[number];
