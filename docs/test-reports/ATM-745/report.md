# ATM-745: the project selector on Bits UI's Combobox

The built dashboard ran in Chromium (Linux) on the e2e fixture's server: three projects (Standard, Second, and Third,
with a task that needs you). Second Project was open. The selector was used by keyboard, in both themes.

| | What was done | Result |
|---|---|---|
| 1 | The chevron next to the title clicked | The list opens with focus in the filter. Second Project, the current one, is highlighted and in bold (`aria-selected`), and the filter names it (`aria-activedescendant`). |
| 2 | ↓ | Third Project is highlighted. Second Project stays the selected one. |
| 3 | `all` typed | Only All Projects is left. |
| 4 | Enter | The overview opens and the list closes. |

![light 1: opened on the current project](light-1-opened-on-the-current-project.png)
![light 2: ↓ highlights the next](light-2-arrow-down-highlights-the-next.png)
![light 3: typing filters](light-3-typing-filters.png)
![dark 1: opened on the current project](dark-1-opened-on-the-current-project.png)
![dark 2: ↓ highlights the next](dark-2-arrow-down-highlights-the-next.png)
![dark 3: typing filters](dark-3-typing-filters.png)

The open selector's screenshots (`visual: project selector`, dark and light) were compared with baselines taken from
the old selector on this machine: they match.

## What changed for the reader

Home and End now move the caret in the filter, as the WAI-ARIA combobox pattern has them, rather than jumping to the
first and last rows. The arrows still move through the rows. A gone project is passed over by the arrows.

## Tests

- Component tests (`ProjectSelector.component.test.ts`): the rows and their order, the disabled gone project, typing
  filters, Enter opens, All Projects by a click, one project without All Projects, and, new, the highlight starting on
  the current project and the arrows moving it, the filter naming it.
- e2e (`projects.spec.ts`): the selector by keyboard, Escape giving focus back to the button, and Home and End
  staying in the filter. `projects`, `app` and `workspaces` pass, `app` in WebKit too.
- The whole functional suite, the timed and WebKit projects pass. The 69 screenshot failures outside Docker are the
  same as before the change.
