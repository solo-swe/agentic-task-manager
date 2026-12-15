# Packs: the wireframes, cards and columns task text can use, besides Mermaid diagrams

atm bundles four CompMD packs (ATM-791), each ambient (no import: write it and it renders) and strict. Task text,
notes, questions, comments and the documents the viewer opens can use them. This is how to write each, from the packs'
own documentation at the versions atm ships: `@comp-markdown/wireframe` 0.1.1, `@comp-markdown/card` and
`@comp-markdown/columns` 0.1.0 (`@comp-markdown/mermaid` 0.1.2 draws ` ```mermaid ` blocks). Write the plain version
first: use one of these only where it helps the reader more than a list or a table would.

## Wireframes

A ` ```wireframe ` block draws a screen from an indented outline, one part per line, in a frame. Give it an `alt`
saying what the screen shows; a reader without the pack sees the code.

````md
```wireframe {alt="The sign-in screen: email, password, and a Sign in button"}
window "Sign in":
  header:
    text "Welcome back" bold
  panel:
    input placeholder="Email" id=email
    input placeholder="Password" type=password
    row justify=between:
      checkbox "Remember me"
      button "Sign in" primary
annotation "Shows an error under the field that failed" target="email" position=right
```
````

- **The outline:** exactly one `window` at the top level, its parts indented under it, then any `annotation` lines,
  also at the top level. A line ending in `:` takes the lines indented below it as children. Indent by 2 or 4 spaces
  (the first indented line chooses), never a tab. A line starting with `#` is a comment.
- **A line** is a part's name, its positional arguments (quoted strings, or a `col`'s width), then attributes
  (`key=value`) and flags (bare words) in any order. In a string, `\n` is a line break, `\"` a quote. Any part takes
  `id="…"`, which an annotation's `target` names.
- **The parts:**
  - frame and layout: `window "Title"` (`device=phone|tablet|browser|desktop`), `header` (`large`), `footer`,
    `panel`, `section "Title"` (`badge="…"`), `row` (`align=left|center|right`, `justify=start|between|around|end`),
    `col 240` / `col 30%` / `col fill`, `grid cols=N rows=M` holding `cell "…" row=N col=M`, `spacer` (in a `row` only),
    `separator`, `divider`;
  - navigation: `tabs` holding `tab "…"` (`active`, `badge="…"`), `list` holding `item "…"` (`chevron`), `tree`
    holding `node "…"` (`collapsed`, `selected`, `icon="…"`), `menubar` holding `menu "…"` holding `menuitem "…"`
    (`shortcut="…"`, `disabled`) and `separator`;
  - content and controls: `text "…"` (`bold`, `italic`, `muted`, `size=small|regular|large`), `button "…"`
    (`primary`, `disabled`, `icon="…"`), `input` (`placeholder="…"`, `type=password`, `disabled`), `combo "…"`
    (`value="…"`, `options="…"`), `checkbox "…"` (`checked`), `radio "…"` (`selected`, `group="…"`), `toggle "…"`
    (`on`, `off`), `progress` (`value=…`, `max=…`, `label="…"`), `image` (`label="…"`, `width=…`, `height=…`),
    `icon` (`name="…"`);
  - `annotation "…" target="<id>" position=left|right|top|bottom`: a numbered note beside the window.
- **A mistake** (a tab in the indentation, an unknown part, a child its parent doesn't take, two windows, an
  annotation whose target no part has) draws nothing: the block shows its code, and the error names its line and column.

## Cards

`::: card` is a box with an image on top, then what you write in it, then a footer. Cards in a `::: grid` make a row
that wraps.

```md
::: card
### The harbor at dusk

A walk along the old quay, an hour before the boats come in.

:: #footer
[Read the walk](docs/harbor.md)
::: /card
```

The title is a heading you write, at the level the text needs. `:: #image` starts the image slot: an image from the
web, by its full address (a relative image shows only in a document the viewer opens). A card without an image or a
footer leaves them out. It is a box
like any other: `::: card {background=subtle border=none}`.

## Columns

`::: columns` puts two or three columns side by side, and stacks them in order on a narrow panel.

```md
::: columns {split=wide-end}
**Ingredients**

- 4 apples

:: #end
**Method**

Peel and slice the apples, then...
::: /columns
```

What you write first is the first column; `:: #middle` starts a middle one and `:: #end` the last. `split` sets the
widths: `even` (the default), `wide-start`, `wide-end`, or `wide-middle` with three columns; `gap` the space between
them (`m` by default).
