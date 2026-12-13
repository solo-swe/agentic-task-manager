// The built-in themes, in picker order. Each has src/themes/<id>.css with a dark and a light token set; the swatch
// (background, accent, green, red of the dark variant) previews it in the theme menu.
import type { ThemeInfo } from '../lib/appearance';

export const THEMES: ThemeInfo[] = [
  { id: 'default', name: 'Default', swatch: ['#0d1117', '#58a6ff', '#3fb950', '#f85149'] },
  { id: 'nord', name: 'Nord', swatch: ['#2e3440', '#88c0d0', '#a3be8c', '#d18d94'] },
  { id: 'solarized', name: 'Solarized', swatch: ['#002b36', '#2f90d4', '#859900', '#e25350'] },
  { id: 'catppuccin', name: 'Catppuccin', swatch: ['#181825', '#89b4fa', '#a6e3a1', '#f38ba8'] },
  { id: 'tokyo-night', name: 'Tokyo Night', swatch: ['#16161e', '#7aa2f7', '#9ece6a', '#f7768e'] },
  { id: 'ayu', name: 'Ayu', swatch: ['#0b0e14', '#e6b450', '#70bf56', '#d95757'] },
  { id: 'night-owl', name: 'Night Owl', swatch: ['#010e1a', '#82aaff', '#22da6e', '#ef5350'] },
  { id: 'gruvbox', name: 'Gruvbox', swatch: ['#1d2021', '#83a598', '#b8bb26', '#fb4934'] },
  { id: 'noctis', name: 'Noctis', swatch: ['#031e22', '#49ace9', '#49e9a6', '#e66533'] },
  { id: 'sublime-material', name: 'Sublime Material', swatch: ['#1c1c1d', '#80cbc4', '#c3e88d', '#ff5370'] },
  { id: 'high-contrast', name: 'High contrast', swatch: ['#000000', '#66ccff', '#5df07f', '#ff6b6b'] },
  // The palettes of the drawn boards (ATM-964: the boards are a style of their own, appearance.ts BOARD_STYLES), their
  // ids those of the themes they were, so a choice made before still holds. Blackboard: slate and chalk
  { id: 'sticky-notes', name: 'Blackboard', swatch: ['#1d2924', '#8fc7ff', '#a6e3a1', '#ff9d92'] },
  // Notebook: the black notebook, its gel pen
  { id: 'hand-drawn', name: 'Notebook', swatch: ['#141417', '#8fb8ff', '#9edc98', '#ff9a90'] },
];

/** A color picker's value while a token's computed color can't be read as `#rrggbb` (Look's theme colors) */
export const PICKER_FALLBACK = '#000000';
