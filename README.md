# mdview

mdview is a desktop app that shows a Markdown file as a report. The core is Rust. The window is a Tauri webview.

## Functions

- The app shows headings, tables, task lists, footnotes, and code blocks with report typography.
- The sidebar shows an outline of the headings and the Markdown files in the same directory.
- The view updates when the file changes on the disk. The position in the document stays the same.
- A link to a different Markdown file opens that file in the window.
- The export button saves the document as a PDF or as a Word file. The Word file keeps the fonts, the colors, the alert boxes, and the task boxes of the app.
- The **Aa** button sets the text size, the font, and the light or dark appearance.
- Each command is also in the menu bar with a keyboard shortcut.

The Word export uses pandoc, version 3.6 or later. Install it with `brew install pandoc`.

## Style syntax

mdview adds color to Markdown with the Pandoc attribute syntax. Other viewers show the syntax as plain text.

| Source                              | Result                                   |
| ----------------------------------- | ---------------------------------------- |
| `[text]{.red}`                      | Text in a theme color                    |
| `[text]{.green .bg-green}`          | Text in a theme color on a tint          |
| `[text]{color=#e63 bg=yellow}`      | Text in an exact color                   |
| `# Heading {.blue}`                 | A heading in a theme color               |
| `==text==`                          | Highlighted text                         |
| `> [!NOTE]`                         | An alert box                             |

The theme colors are `red`, `orange`, `yellow`, `green`, `blue`, `purple`, and `gray`. Each theme color has a `bg-` class. The alert types are `NOTE`, `TIP`, `IMPORTANT`, `WARNING`, and `CAUTION`.

Raw HTML in a document is not shown. See `sample.md` for an example of each element.

## Build the app

1. Install Rust, Node.js, and the Xcode command line tools.
2. Run `npm install`.
3. Run `npm run tauri build -- --bundles app`.
4. Copy `src-tauri/target/release/bundle/macos/mdview.app` to `/Applications`.

## Open a file

Use one of these methods:

- Select **File > Open** (Command-O).
- Run `open -a mdview file.md`.
- Drop a file on the window.
- Run the binary with a path: `mdview.app/Contents/MacOS/mdview file.md`.

## Make mdview the default app for Markdown

1. Select a `.md` file in Finder.
2. Press Command-I.
3. Select mdview in the **Open with** list.
4. Click **Change All**.

After this procedure, `open file.md` shows the file in mdview.

## Do the tests

Run `cargo test` in the `src-tauri` directory.
