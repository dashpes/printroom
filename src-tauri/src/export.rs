//! Markdown to docx, with pandoc.
//!
//! pandoc does the conversion. `docx.lua` is a pandoc filter that keeps the
//! colors of the style syntax: pandoc has no text color in docx, so the
//! filter writes raw OpenXML runs. The filter takes the color values from an
//! allowlist. Raw OpenXML in the document stays off, because the document is
//! not trusted.
//!
//! `reference.docx` gives the fonts, the sizes, and the styles of the boxes.
//! `make_reference_docx.py` makes it from the default of pandoc.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::AppState;

const FILTER: &str = include_str!("docx.lua");
const REFERENCE: &[u8] = include_bytes!("reference.docx");

/// The pandoc input format. The extensions match the options in `render.rs`.
/// `-raw_attribute` stops raw OpenXML in the document.
const FROM: &str = "markdown+mark+alerts+autolink_bare_uris-raw_attribute";

/// The directories where Homebrew puts pandoc. An app that starts from
/// Finder has a short PATH that does not contain these directories.
const HOMEBREW_DIRS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];

/// Save the current file as a docx file. The user selects the path in a
/// save dialog. Return the path, or `None` if the user cancels the dialog.
///
/// The command is async because Tauri runs a sync command on the main
/// thread, and the dialog and pandoc block the thread until they finish.
#[tauri::command]
pub async fn export_docx(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let source = state
        .current
        .lock()
        .unwrap()
        .clone()
        .ok_or("No file is open. Open a Markdown file, then do the export again.")?;

    let mut dialog = app
        .dialog()
        .file()
        .set_file_name(docx_name(&source))
        .add_filter("Word document", &["docx"]);
    if let Some(dir) = source.parent() {
        dialog = dialog.set_directory(dir);
    }
    let Some(output) = dialog.blocking_save_file() else {
        return Ok(None);
    };
    let output = output.into_path().map_err(|e| e.to_string())?;

    convert(&source, &output)?;
    Ok(Some(output.to_string_lossy().into_owned()))
}

/// Convert the Markdown file `source` to the docx file `output`.
fn convert(source: &Path, output: &Path) -> Result<(), String> {
    let pandoc = find_pandoc(std::env::var_os("PATH").as_deref()).ok_or(
        "Cannot find pandoc. Install pandoc with the command \"brew install pandoc\". \
         Then do the export again.",
    )?;

    // A unique name, so that two exports at the same time do not share the file.
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_nanos())
        .unwrap_or_default();
    let filter = std::env::temp_dir().join(format!("printroom-docx-{nanos}.lua"));
    let reference = std::env::temp_dir().join(format!("printroom-docx-{nanos}.docx"));
    let written =
        std::fs::write(&filter, FILTER).and_then(|()| std::fs::write(&reference, REFERENCE));

    let result = written
        .map_err(|e| format!("Cannot write the pandoc files to the temporary directory: {e}"))
        .and_then(|()| {
            Command::new(&pandoc)
                .args(pandoc_args(source, output, &filter, &reference))
                .output()
                .map_err(|e| format!("Cannot start {}: {e}", pandoc.display()))
        });
    let _ = std::fs::remove_file(&filter);
    let _ = std::fs::remove_file(&reference);

    let result = result?;
    if !result.status.success() {
        return Err(format!(
            "pandoc cannot convert {}: {}",
            source.display(),
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    Ok(())
}

/// The name that the save dialog suggests: `report.md` gives `report.docx`.
fn docx_name(source: &Path) -> String {
    let stem = source.file_stem().unwrap_or(OsStr::new("document"));
    format!("{}.docx", stem.to_string_lossy())
}

/// Find pandoc in the directories of `path_var`, then in the Homebrew directories.
///
/// A PATH entry that is not an absolute path is ignored. An empty entry or
/// `.` is the current directory, and a file with the name `pandoc` in the
/// directory of a document must not run.
fn find_pandoc(path_var: Option<&OsStr>) -> Option<PathBuf> {
    let path_dirs = path_var
        .map(std::env::split_paths)
        .into_iter()
        .flatten()
        .filter(|dir| dir.is_absolute());
    let homebrew_dirs = HOMEBREW_DIRS.iter().map(PathBuf::from);
    path_dirs
        .chain(homebrew_dirs)
        .map(|dir| dir.join("pandoc"))
        .find(|path| path.is_file())
}

/// The arguments for pandoc.
///
/// `--sandbox` stops pandoc from reading files other than the files in these
/// arguments, and from the network. Without it, an image in the document
/// with the path of a private file puts that file into the docx, and an
/// image with a web address makes a request to that address.
fn pandoc_args(source: &Path, output: &Path, filter: &Path, reference: &Path) -> Vec<OsString> {
    vec![
        source.into(),
        "--from".into(),
        FROM.into(),
        "--to".into(),
        "docx".into(),
        "--sandbox".into(),
        "--lua-filter".into(),
        filter.into(),
        "--reference-doc".into(),
        reference.into(),
        "--output".into(),
        output.into(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new empty directory for one test.
    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("printroom-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn docx_name_replaces_the_extension() {
        assert_eq!(docx_name(Path::new("/notes/report.md")), "report.docx");
        assert_eq!(docx_name(Path::new("/notes/v1.2.markdown")), "v1.2.docx");
    }

    #[test]
    fn pandoc_args_name_the_files_and_the_sandbox() {
        let args = pandoc_args(
            Path::new("/notes/report.md"),
            Path::new("/out/report.docx"),
            Path::new("/tmp/filter.lua"),
            Path::new("/tmp/reference.docx"),
        );
        let expected = [
            "/notes/report.md",
            "--from",
            FROM,
            "--to",
            "docx",
            "--sandbox",
            "--lua-filter",
            "/tmp/filter.lua",
            "--reference-doc",
            "/tmp/reference.docx",
            "--output",
            "/out/report.docx",
        ];
        assert_eq!(args, expected.map(OsString::from));
    }

    #[test]
    fn find_pandoc_looks_in_path_first() {
        let dir = test_dir("find");
        std::fs::write(dir.join("pandoc"), "").unwrap();
        let path_var = std::env::join_paths([Path::new("/nonexistent"), &dir]).unwrap();
        assert_eq!(find_pandoc(Some(&path_var)), Some(dir.join("pandoc")));
    }

    #[test]
    fn find_pandoc_ignores_a_directory_with_the_name() {
        let dir = test_dir("dir");
        std::fs::create_dir(dir.join("pandoc")).unwrap();
        let found = find_pandoc(Some(dir.as_os_str()));
        assert_ne!(found, Some(dir.join("pandoc")));
    }

    #[test]
    fn find_pandoc_ignores_the_current_directory() {
        let dir = test_dir("relative");
        std::fs::write(dir.join("pandoc"), "").unwrap();
        // The test must not change the current directory of the process,
        // so it uses a relative path that goes to the same file.
        let relative = pathdiff(&dir);
        assert!(relative.join("pandoc").is_file());
        for path_var in [relative.as_os_str(), OsStr::new("")] {
            let found = find_pandoc(Some(path_var));
            assert!(found.as_ref().is_none_or(|path| path.is_absolute()), "{found:?}");
            assert_ne!(found, Some(relative.join("pandoc")));
        }
    }

    /// A relative path from the current directory to `target`.
    fn pathdiff(target: &Path) -> PathBuf {
        let depth = std::env::current_dir().unwrap().components().count() - 1;
        let up: PathBuf = std::iter::repeat_n("..", depth).collect();
        up.join(target.strip_prefix("/").unwrap())
    }

    #[test]
    fn export_does_not_read_a_file_that_the_document_names() {
        let secret = test_dir("secret-source").join("key.txt");
        std::fs::write(&secret, "TOP-SECRET-KEY-MATERIAL").unwrap();
        let markdown = format!("![chart]({})\n\n![remote](http://127.0.0.1:9/x.png)", secret.display());
        let Some(docx) = export("secret", &markdown) else {
            return;
        };
        let listing = Command::new("unzip").arg("-l").arg(&docx).output().unwrap();
        let listing = String::from_utf8_lossy(&listing.stdout).into_owned();
        assert!(!listing.contains("word/media/"), "{listing}");
        let bytes = std::fs::read(&docx).unwrap();
        let needle = b"TOP-SECRET-KEY-MATERIAL";
        assert!(!bytes.windows(needle.len()).any(|window| window == needle));
    }

    /// Convert `markdown` with the real pandoc and return the docx file.
    /// Return `None` if pandoc is not installed.
    fn export(name: &str, markdown: &str) -> Option<PathBuf> {
        if find_pandoc(std::env::var_os("PATH").as_deref()).is_none() {
            eprintln!("pandoc is not installed; the test does nothing");
            return None;
        }
        let dir = test_dir(name);
        let source = dir.join("test.md");
        let output = dir.join("test.docx");
        std::fs::write(&source, markdown).unwrap();
        convert(&source, &output).unwrap();
        Some(output)
    }

    /// Return one file of a docx file, for example `word/document.xml`.
    fn docx_part(docx: &Path, part: &str) -> String {
        let unzip = Command::new("unzip")
            .arg("-p")
            .arg(docx)
            .arg(part)
            .output()
            .unwrap();
        assert!(unzip.status.success());
        String::from_utf8(unzip.stdout).unwrap()
    }

    /// Convert `markdown` and return `word/document.xml`, or `None` if
    /// pandoc is not installed.
    fn document_xml(name: &str, markdown: &str) -> Option<String> {
        export(name, markdown).map(|docx| docx_part(&docx, "word/document.xml"))
    }

    #[test]
    fn sample_keeps_colors_highlight_table_and_footnote() {
        let sample = include_str!("../../sample.md");
        let Some(xml) = document_xml("sample", sample) else {
            return;
        };
        // [red]{.red}, [passed]{.green .bg-green}, [reversed]{color=white bg=#1a5fb4}
        assert!(xml.contains(r#"<w:color w:val="D70015"/></w:rPr><w:t xml:space="preserve">red<"#));
        assert!(xml.contains(
            r#"<w:color w:val="1D7A34"/><w:shd w:val="clear" w:color="auto" w:fill="E4EFE7"/>"#
        ));
        assert!(xml.contains(
            r#"<w:color w:val="FFFFFF"/><w:shd w:val="clear" w:color="auto" w:fill="1A5FB4"/>"#
        ));
        // [this is **bold** and *italic*]{.orange}
        assert!(xml.contains(r#"<w:b/><w:color w:val="C93400"/>"#));
        // ### A colored heading {.purple}
        assert!(
            xml.contains(r#"<w:color w:val="8944AB"/></w:rPr><w:t xml:space="preserve">colored<"#)
        );
        // ==highlight== has the fill of --mark, not the Word highlighter.
        assert!(xml.contains(
            r#"<w:shd w:val="clear" w:color="auto" w:fill="FFE58A"/></w:rPr><w:t xml:space="preserve">highlight<"#
        ));
        assert!(!xml.contains("<w:highlight"));
        assert!(xml.contains(r#"<w:tblStyle w:val="Table" />"#));
        assert!(xml.contains("w:footnoteReference"));
    }

    #[test]
    fn sample_alerts_are_boxes_with_the_title_in_the_first_paragraph() {
        let sample = include_str!("../../sample.md");
        let Some(xml) = document_xml("alerts", sample) else {
            return;
        };
        for style in ["AlertNote", "AlertTip", "AlertWarning", "AlertCaution"] {
            assert!(
                xml.contains(&format!(r#"<w:tblStyle w:val="{style}" />"#)),
                "{style}"
            );
        }
        assert!(xml.contains(
            r#"<w:rStyle w:val="AlertTitle"/><w:color w:val="0060D0"/></w:rPr><w:t xml:space="preserve">Note</w:t></w:r><w:r><w:br/></w:r>"#
        ));
        assert!(xml.contains(r#"<w:tblStyle w:val="BlockQuote" />"#));
        // 4 alerts, 1 table, and 1 block quote: each has an empty paragraph
        // after it for the space.
        assert_eq!(xml.matches(r#"<w:pStyle w:val="TableSpace" />"#).count(), 6);
    }

    #[test]
    fn task_list_keeps_the_boxes() {
        let Some(xml) = document_xml("tasks", "- [x] Done\n- [ ] Open\n") else {
            return;
        };
        let item = |box_char: &str, text: &str| {
            format!(
                r#"<w:pStyle w:val="TaskItem" /></w:pPr><w:r><w:rPr><w:rStyle w:val="TaskBox"/></w:rPr><w:t xml:space="preserve">{box_char}</w:t></w:r><w:r><w:tab/></w:r><w:r><w:t xml:space="preserve">{text}<"#
            )
        };
        assert!(xml.contains(&item("\u{2611}", "Done")), "{xml}");
        assert!(xml.contains(&item("\u{2610}", "Open")), "{xml}");
        assert!(
            !xml.contains("w:numPr"),
            "a task list is not a Word list: {xml}"
        );
    }

    #[test]
    fn list_with_a_plain_item_stays_a_list() {
        let Some(xml) = document_xml("mixed", "- [x] Done\n- Plain\n") else {
            return;
        };
        assert!(xml.contains("w:numPr"), "{xml}");
        assert!(!xml.contains("TaskItem"), "{xml}");
    }

    #[test]
    fn horizontal_rule_is_a_styled_paragraph() {
        let Some(xml) = document_xml("rule", "Above\n\n---\n\nBelow\n") else {
            return;
        };
        assert!(
            xml.contains(r#"<w:pStyle w:val="HorizontalRule" />"#),
            "{xml}"
        );
        assert!(!xml.contains("o:hr"), "{xml}");
    }

    #[test]
    fn export_uses_the_reference_styles() {
        let Some(docx) = export("styles", "# Title\n") else {
            return;
        };
        let styles = docx_part(&docx, "word/styles.xml");
        assert!(styles.contains(r#"<w:rFonts w:ascii="Georgia""#));
        assert!(styles.contains(r#"w:styleId="AlertNote""#));
        assert!(styles.contains(r#"w:styleId="SourceCode""#));
        // Heading 1 is near-black sans, not the blue of pandoc.
        let start = styles.find(r#"w:styleId="Heading1""#).unwrap();
        let end = start + styles[start..].find("</w:style>").unwrap();
        let heading = &styles[start..end];
        assert!(heading.contains(r#"w:ascii="Helvetica Neue""#), "{heading}");
        assert!(heading.contains(r#"<w:color w:val="1D1D1F""#), "{heading}");
    }

    #[test]
    fn reference_doc_is_a_zip_file() {
        assert!(REFERENCE.starts_with(b"PK\x03\x04"));
    }

    #[test]
    fn document_cannot_add_raw_openxml() {
        let markdown = "`<w:r><w:t>injected</w:t></w:r>`{=openxml}\n\n\
                        [x]{color=\"#e63\\\"/><w:b/>\"}\n\n\
                        [5 < 6 & 7]{.red}\n";
        let Some(xml) = document_xml("raw", markdown) else {
            return;
        };
        assert!(!xml.contains("<w:t>injected</w:t>"), "{xml}");
        assert!(!xml.contains("<w:b/>"), "{xml}");
        assert!(xml.contains(">&lt;<"), "{xml}");
        assert!(xml.contains(">&amp;<"), "{xml}");
    }
}
