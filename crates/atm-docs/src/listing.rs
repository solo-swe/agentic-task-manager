use atm_common::document::{DocumentKind, DocumentList, DocumentSummary, ListedSubmodule};
use atm_common::{DocumentPath, Error, FileStamp, ObjectId, ProjectPath, Result};
use atm_vcs::Vcs;
use serde_json::json;

use crate::document_kind;

/// The most documents a listing gives (Hakan, CR-137); past that, how many more.
pub const LIST_MAX: usize = 500;
const QUERY_MAX: usize = 200;
const TITLE_BYTES: usize = 8192;
const TITLE_MAX: usize = 200;
const SUBMODULE_DEPTH: usize = 8;

struct DocumentRecord {
    path: DocumentPath,
    vcs: Vcs,
    inside: ProjectPath,
    tracked: bool,
    stamp: FileStamp,
}

struct Walk {
    documents: Vec<DocumentRecord>,
    submodules: Vec<ListedSubmodule>,
    heads: Vec<Option<ObjectId>>,
}

fn walk(vcs: &Vcs, folder: Option<&ProjectPath>, depth: usize, into: &mut Walk) {
    let Some(listing) = vcs.listed_files() else {
        return;
    };
    into.heads.push(vcs.head());
    let prefix = folder.map(|f| format!("{f}/")).unwrap_or_default();
    for file in listing.files {
        let path = format!("{prefix}{}", file.path);
        if document_kind(&path).0 != DocumentKind::Markdown {
            continue;
        }
        let Ok(path) = DocumentPath::parse(&path) else {
            continue;
        };
        let Some(stamp) = vcs.file_stamp(&file.path) else {
            continue;
        };
        into.documents.push(DocumentRecord {
            path,
            vcs: vcs.clone(),
            inside: file.path,
            tracked: file.tracked,
            stamp,
        });
    }
    for sub in listing.submodules {
        let shown = folder.map_or_else(|| sub.path.clone(), |f| f.join(&sub.path));
        into.submodules.push(ListedSubmodule {
            path: shown.clone(),
            checked_out: sub.checked_out,
        });
        if sub.checked_out
            && depth < SUBMODULE_DEPTH
            && let Some(inner) = vcs.submodule_at(sub.path.as_str())
        {
            walk(&inner, Some(&shown), depth + 1, into);
        }
    }
}

fn found(vcs: Option<&Vcs>) -> Option<Walk> {
    let vcs = vcs.filter(|v| v.in_repository())?;
    let mut into = Walk {
        documents: Vec::new(),
        submodules: Vec::new(),
        heads: Vec::new(),
    };
    walk(vcs, None, 0, &mut into);
    into.documents.sort_by(|a, b| a.path.cmp(&b.path));
    into.documents.dedup_by(|a, b| a.path == b.path);
    into.submodules.sort_by(|a, b| a.path.cmp(&b.path));
    Some(into)
}

/// A document's title (§3): its first level-one heading in its first 8 KB, an ATX one (`# Title`) or a Setext one
/// (`Title` over `===`), outside front matter and fenced code; else its file's name without `.md` or `.markdown`.
#[must_use]
pub fn document_title(start: &[u8], path: &str) -> String {
    let text = String::from_utf8_lossy(start);
    let mut lines = text.lines().peekable();
    if lines.peek().is_some_and(|l| l.trim_end() == "---") {
        lines.next();
        for line in lines.by_ref() {
            if matches!(line.trim_end(), "---" | "...") {
                break;
            }
        }
    }
    let mut fence: Option<&str> = None;
    let mut previous: Option<&str> = None;
    for line in lines {
        let indent = line.len() - line.trim_start_matches(' ').len();
        let body = if indent <= 3 { &line[indent..] } else { "" };
        if let Some(open) = fence {
            if body.trim_end().starts_with(open) {
                fence = None;
            }
            previous = None;
            continue;
        }
        if body.starts_with("```") || body.starts_with("~~~") {
            fence = Some(&body[..3]);
            previous = None;
            continue;
        }
        if let Some(heading) = atx_title(body) {
            return capped(heading);
        }
        let underline = body.trim_end();
        if let Some(above) = previous
            && !underline.is_empty()
            && underline.chars().all(|c| c == '=')
        {
            return capped(above.trim());
        }
        previous = (!body.trim().is_empty() && indent <= 3).then_some(line);
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    let lower = name.to_ascii_lowercase();
    let cut = [".markdown", ".md"]
        .iter()
        .find(|e| lower.ends_with(*e))
        .map_or(name.len(), |e| name.len() - e.len());
    capped(&name[..cut])
}

fn atx_title(body: &str) -> Option<&str> {
    let rest = body.strip_prefix('#')?;
    if !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return None;
    }
    let text = rest.trim();
    let closed = text.trim_end_matches('#');
    let text = if closed.len() < text.len() && (closed.is_empty() || closed.ends_with([' ', '\t']))
    {
        closed.trim_end()
    } else {
        text
    };
    (!text.is_empty()).then_some(text)
}

fn capped(text: &str) -> String {
    if text.chars().count() <= TITLE_MAX {
        return text.to_string();
    }
    text.chars().take(TITLE_MAX - 1).collect::<String>() + "…"
}

fn matches(words: &[String], title: &str, path: &str) -> bool {
    let (title, path) = (title.to_lowercase(), path.to_lowercase());
    words
        .iter()
        .all(|w| title.contains(w.as_str()) || path.contains(w.as_str()))
}

/// The project's documents (docs/documents-design.md §2–§3, §5): `{git, documents: [{path, title, bytes,
/// modified_at, tracked}], submodules: [{path, checked_out}], more}`, the documents by path, at most [`LIST_MAX`], and
/// `more` those past it. `query` (every word in a document's title or path, any case) is matched before the cut.
/// Without git: no documents (`git` false), the page says why.
///
/// # Errors
/// `Invalid` for a query of more than 200 characters.
pub fn list_documents(vcs: Option<&Vcs>, query: &str) -> Result<DocumentList> {
    let query = query.trim();
    if query.chars().count() > QUERY_MAX {
        return Err(Error::Invalid(format!(
            "a search of at most {QUERY_MAX} characters"
        )));
    }
    let Some(walk) = found(vcs) else {
        return Ok(DocumentList::without_git());
    };
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let title = |f: &DocumentRecord| {
        let start = f
            .vcs
            .read_file_start(&f.inside, TITLE_BYTES)
            .unwrap_or_default();
        document_title(&start, f.path.as_str())
    };
    let mut shown: Vec<(DocumentRecord, String)> = Vec::new();
    let mut total = 0;
    for document in walk.documents {
        if words.is_empty() {
            total += 1;
            if shown.len() < LIST_MAX {
                let t = title(&document);
                shown.push((document, t));
            }
            continue;
        }
        let t = title(&document);
        if matches(&words, &t, document.path.as_str()) {
            total += 1;
            if shown.len() < LIST_MAX {
                shown.push((document, t));
            }
        }
    }
    let documents: Vec<DocumentSummary> = shown
        .into_iter()
        .map(|(f, title)| DocumentSummary {
            path: f.path,
            title,
            bytes: f.stamp.size,
            modified_at: f.stamp.modified_at(),
            tracked: f.tracked,
        })
        .collect();
    Ok(DocumentList {
        git: true,
        more: total - documents.len(),
        documents,
        submodules: walk.submodules,
    })
}

/// What a listing is made from, cheap to read, for its `ETag` (§3): each repository's `HEAD`, and every document's
/// path, size and time, the submodules' and the untracked ones too. The same text while none of them changes; none
/// without git.
#[must_use]
pub fn documents_stamp(vcs: Option<&Vcs>) -> Option<String> {
    let walk = found(vcs)?;
    let heads: Vec<&str> = walk
        .heads
        .iter()
        .map(|head| head.as_ref().map_or("", ObjectId::as_str))
        .collect();
    let mut lines = vec![heads.join(" ")];
    lines.extend(walk.documents.iter().map(|f| {
        let FileStamp { size, modified } = f.stamp;
        format!("{}\t{size}\t{modified}\t{}", f.path, f.tracked)
    }));
    lines.extend(walk.submodules.iter().map(|s| json!(s).to_string()));
    Some(lines.join("\n"))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
