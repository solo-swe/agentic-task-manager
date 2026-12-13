// I26 (ATM-1016): the app's page runs with Object.prototype frozen, its frames don't. Tauri's own freezePrototype
// reaches CompMD's frames on Windows (wry adds every script to every frame there), where it stops Mermaid drawing; a
// frame's window.top is never itself, so only the page is frozen, on every platform.
if (window.top === window) Object.freeze(Object.prototype);
