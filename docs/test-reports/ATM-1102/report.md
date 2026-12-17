# ATM-1102: task text renders like documents, under atm serve and in the app

The texts under test each start with a frontmatter of their own:

- **A task's description** imports the chart pack from the registry, reads `docs/tests/task-sales.csv` (six months
  of sales, committed to the project) and sets `title`. Its body uses `md.doc.title`, the task's own
  `md.data.task.name` and `md.data.task.status`, counts the CSV's rows and draws them as a bar chart.
- **A review's summary** reads the same CSV and lists its rows with `::: each`.
- **A comment on that review** imports the chart pack, reads the CSV and draws it as a line chart.

## Linux (the Docker harness, `tests/remote-e2e/`)

| | Where | Result |
|---|---|---|
| 1 | atm serve, a local project, the task's page, in Chromium | The heading says "Sales so far: Task text with its own frontmatter (todo)", so the text's own fields and `md.data.task` are both there. "The CSV has 6 rows", read from the project through the documents route. The chart pack came from the registry and the bars are drawn. No `---` block shows as text. |
| 2 | atm serve, the same project, the review's Overview | The summary lists the six months and the comment draws its line chart. |
| 3 | the app (WebKitGTK), the local project | The same for the task, the summary and the comment, with no warning. |
| 4 | the app, alpha on box (a remote project) | The same: the CSV was read from box. |

![atm serve, the task](01-linux-web-task.png)
![atm serve, the review](02-linux-web-review.png)
![The app, a project on box: the task](03-linux-app-remote-task.png)
![The app, a project on box: the review](04-linux-app-remote-review.png)

## Windows (the VM, WebView2)

| | Where | Result |
|---|---|---|
| 5 | the app, a local project, the task's page | Heading, "6 rows" and the bar chart, as on Linux |

The VM has no git, so no review can be opened there (`atm review create` says reviews are of changes in git). The
review page's texts use the same reader as the task's, and items 2 to 4 covered them. As in ATM-1101, the console had a
`500` for `_app/version.json` and Tauri's "couldn't find callback id" warnings from the test reloading the page;
neither comes from this change.

![Windows, the task](05-windows-app-task.png)

## Tests

- Unit (`tests/unit/compmd.test.ts`), `ownFrontmatter`:
  - it reads a block and returns the text after it;
  - its forms: an empty block, a byte order mark, CRLF, trailing spaces, a text that ends at the block;
  - it returns none for no block first, a block never closed, a list, a scalar, or YAML that doesn't parse;
  - with YAML's core schema, a date stays a string.
- Unit (`tests/unit/compmd.test.ts`), the merge:
  - the text's fields, imports and data are kept, after the task's entry;
  - the version is always the dashboard's;
  - an entry of the text's own named `task` is left out;
  - a text that is no task's keeps only its own data;
  - a malformed `md` or `md.data` is ignored;
  - `textDocument` and `compmdRequest`.
- Unit (`tests/unit/project-documents.test.ts`): `projectText` reads a file of the working copy, and returns none for a
  file with no text or a failed load.
- Component (`CompMd.component.test.ts`): task text with its own frontmatter reads the file it names and renders it
  beside `md.data.task`. A text without one reads nothing.
- Integration, against CompMD's real processor (`compmd-processor.integration.test.ts`):
  - its data file renders its rows beside the task and its own fields;
  - its own `task` entry can't replace the task;
  - without the files given, the source is missing (F026) and the rest still renders;
  - the remote source and the pack it names are listed for the page to fetch, and the frontmatter isn't shown.
