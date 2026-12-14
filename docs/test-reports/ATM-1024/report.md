# ATM-1024: the menu's shortcuts on Windows and Linux

Tested on 2026-12-13 in the Windows 11 VM, with a release build of the app from this change (cross-compiled, WebView2),
keys typed through the VM's keyboard; each keydown the page heard was recorded over the webview's debugging port.

## What was checked

| Key | Menu item | Result | Screenshot |
|---|---|---|---|
| (start) | | A project's Kanban, sidebar closed | [210](210-cdp-app.png) |
| Ctrl+B | View ▸ Show Sidebar | The sidebar opens | [211](211-ctrl-b.png) |
| Ctrl+Alt+F | View ▸ Show Filters | The filters open | [218](218-ctrl-alt-f.png) |
| Ctrl+Shift+O | Go ▸ Projects Overview | The Projects Overview opens | [213](213-overview.png) |
| Alt+← | Go ▸ Back | Back to the project's Kanban | [214](214-back.png) |
| Ctrl+, | Settings | Settings open | [215](215-settings.png) |
| F1 | Help | Help opens | [216](216-help.png) |

In the recording each of these keys' keydown reached the page and was taken (`defaultPrevented`): the page ran the
item, and the webview did nothing of its own with the key. Ctrl+3 (Go ▸ third project row) was taken too.

## Not checked in the VM

**Ctrl+Alt+digit** (the views, Ctrl+Alt+2 Kanban, Ctrl+Alt+3 List) never reaches Windows from the VM's keyboard:
QEMU's VNC server keeps Ctrl+Alt+1–9 for itself (it switches its consoles), so not even Edge hears a keydown for
it, while Ctrl+Alt+F and Ctrl+3 come through. The page matches these keys like any other (the unit tests in
`menu-keys.test.ts`), and the Linux and Windows parts of the title-bar e2e test press Ctrl+Alt+2 and Ctrl+Alt+3 and
see the view change.

## Automated

- `menu-keys.test.ts`: accelerators to keys, exact modifiers, held keys, a field's own keys.
- `AppMenus.component.test.ts`: a shortcut runs its item and its default is prevented, others don't.
- `app.spec.ts`, the title bar: on Linux and Windows a key runs its item; on macOS the page leaves it to the
  system's menu bar.
- `menu/tests.rs`: the hidden bar on Windows and Linux has no shortcuts; macOS's keeps them.
