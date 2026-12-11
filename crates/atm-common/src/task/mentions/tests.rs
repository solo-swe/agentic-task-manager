//! Which paths task text mentions: in inline code or as a link's target, outside fenced blocks, and only what reads
//! as a path in the project.

use super::mentioned_paths;

fn mentioned(text: &str) -> Vec<String> {
    mentioned_paths(text)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn text_without_code_or_links_mentions_nothing() {
    assert_eq!(mentioned(""), Vec::<String>::new());
    assert_eq!(
        mentioned("Change docs/x.md and src/a.rs as before."),
        Vec::<String>::new()
    );
}

#[test]
fn inline_code_and_link_targets_are_mentions_in_the_order_written() {
    assert_eq!(
        mentioned(
            "See [the routes](docs/x.md#routes), then `src/app.ts#L40` and `Cargo.toml`.\n\
             Also [here](<docs/a.md> \"A title\") and `a.rs` again: `a.rs`."
        ),
        [
            "docs/x.md",
            "src/app.ts",
            "Cargo.toml",
            "docs/a.md",
            "a.rs",
            "a.rs"
        ]
    );
}

#[test]
fn a_place_in_the_file_is_left_off() {
    assert_eq!(
        mentioned(
            "`src/a.rs:40`, `src/b.rs:40:2`, [it](docs/x.md#:~:text=SR%2D2.1), [q](docs/y.md?plain=1), `./c/d.md`"
        ),
        ["src/a.rs", "src/b.rs", "docs/x.md", "docs/y.md", "c/d.md"]
    );
}

#[test]
fn folders_and_dotfiles_are_paths() {
    assert_eq!(
        mentioned("`docs/agent/`, `.gitignore`, `.agentic-task-manager/tasks.json`"),
        [
            "docs/agent/",
            ".gitignore",
            ".agentic-task-manager/tasks.json"
        ]
    );
}

#[test]
fn what_doesnt_read_as_a_path_in_the_project_is_left_out() {
    // A command, a flag, a key, a version, a name in code, a pattern, a URL, a mail address, a path outside the
    // project, one that is empty, one with an empty part, a number pair, a home path and an anchor in the page
    let text = "`atm task state`, `--dir`, `-p/x.md`, `ATM-956`, `0.41.0`, `v1.2`, `Task::files()`, `e.g.`, \
                `*.rs`, [site](https://example.com/a.html), [mail](mailto:a@b.co), `/etc/passwd`, `../out/a.rs`, \
                `C:\\a.rs`, ` `, [empty](), `a//b.rs`, `1/2`, `~/.ssh`, [top](#routes)";
    assert_eq!(mentioned(text), Vec::<String>::new());
}

#[test]
fn paths_in_a_fenced_block_are_left_out() {
    let text = "Before `a.rs`.\n\
                ```sh\n\
                cat `b.rs`\n\
                ~~~\n\
                [c](c.rs)\n\
                ```\n\
                ~~~\n\
                `d.rs`\n\
                ~~~\n\
                After `e.rs`.";
    assert_eq!(mentioned(text), ["a.rs", "e.rs"]);
}

#[test]
fn backticks_close_on_a_run_as_long_and_without_one_are_text() {
    assert_eq!(
        mentioned("``a.rs`` and `` `b.rs` ``, an open ` then [x](x.md) and a lone ] bracket"),
        ["a.rs", "x.md"]
    );
    assert_eq!(mentioned("[unclosed](docs/u.md"), ["docs/u.md"]);
}

#[test]
fn a_reference_links_definition_is_a_mention_of_its_target() {
    let text = "See [the routes][r] and [x] [i] here.\n\
                [r]: docs/x.md#routes \"The routes\"\n  \
                [b]: <docs/b.md>\n\
                [c]:\n\
                []: docs/e.md\n\
                [a [b]: docs/f.md\n\
                [g]: https://example.com/g.md\n\
                See [h]: docs/h.md\n\
                ```\n\
                [k]: docs/k.md\n\
                ```";
    assert_eq!(mentioned(text), ["docs/x.md", "docs/b.md"]);
}

#[test]
fn a_link_in_code_is_code() {
    assert_eq!(mentioned("`[x](a.rs)`"), Vec::<String>::new());
}
