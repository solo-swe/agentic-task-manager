# ATM-1075: project colors that are distinct in every theme

Tested on 2026-12-19 in Chromium, against the build. Each picture is the project color menu on the All projects
board (a project's swatch in the legend, clicked), in each theme and mode. Its eight choices are `--project-1` …
`--project-8`, in the workspace colors' order: green, blue, purple, orange, pink, cyan, yellow, red.

The numbers are checked, not judged from the pictures: `tests/checks/project-palette.test.ts` checks that every two
colors are at least 15 apart (OKLab ×100) and that each reads as a label on the surface and on its tint, in every theme
and mode (`docs/theme-validation.md`, *Project colors*).

| Theme | Dark | Light |
|---|---|---|
| Default | ![](default-dark.png) | ![](default-light.png) |
| Ayu | ![](ayu-dark.png) | ![](ayu-light.png) |
| Catppuccin | ![](catppuccin-dark.png) | ![](catppuccin-light.png) |
| Gruvbox | ![](gruvbox-dark.png) | ![](gruvbox-light.png) |
| Hand-drawn | ![](hand-drawn-dark.png) | ![](hand-drawn-light.png) |
| High contrast | ![](high-contrast-dark.png) | ![](high-contrast-light.png) |
| Night Owl | ![](night-owl-dark.png) | ![](night-owl-light.png) |
| Noctis | ![](noctis-dark.png) | ![](noctis-light.png) |
| Nord | ![](nord-dark.png) | ![](nord-light.png) |
| Solarized | ![](solarized-dark.png) | ![](solarized-light.png) |
| Sticky notes | ![](sticky-notes-dark.png) | ![](sticky-notes-light.png) |
| Sublime Material | ![](sublime-material-dark.png) | ![](sublime-material-light.png) |
| Tokyo Night | ![](tokyo-night-dark.png) | ![](tokyo-night-light.png) |

Seen: the eight swatches are distinct in each theme, and each looks like its name. One exception: Sublime Material
light's orange is a dark rust-brown, the only orange that kept its palette's colors 15 apart there.
