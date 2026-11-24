---
name: printroom
description: Use when you write a Markdown file that a person will read in the Printroom app, such as a report, a summary, a plan, a review, or a handoff note. Gives the Printroom style syntax (color, highlight, size, alert boxes) and the rules that make a report easy to read.
---

# Write Markdown for Printroom

Printroom is a desktop app that shows a Markdown file as a report. It adds color, highlight, size, and alert boxes to standard Markdown. Use this skill to write a file that a person can read quickly.

Use the style syntax only when the reader has Printroom. Other viewers show `[text]{.red}` as plain text.

## Style syntax

| Source | Result |
| --- | --- |
| `[text]{.red}` | Text in a theme color |
| `[text]{.green .bg-green}` | Text in a theme color on a tint, as a status label |
| `[text]{.small}` or `[text]{.large}` | Smaller or larger text |
| `[text]{color=#e63 bg=yellow}` | Text in an exact color |
| `## Heading {.blue}` | A heading in a theme color |
| `==text==` | Highlighted text |
| `> [!NOTE]` | An alert box |

- The theme colors are `red`, `orange`, `yellow`, `green`, `blue`, `purple`, and `gray`.
- Each theme color has a tint class: `bg-red`, `bg-orange`, and so on.
- The alert types are `NOTE`, `TIP`, `IMPORTANT`, `WARNING`, and `CAUTION`.
- A span can contain bold, italic, and code: ``[**3 failures** in `auth`]{.red}``.
- Classes can be combined: `[text]{.red .large}`.

An alert box is a block quote. The first line is the type:

```markdown
> [!WARNING]
> The migration locks the `orders` table for 40 seconds.
```

Standard Markdown also works: tables, task lists (`- [ ]` and `- [x]`), footnotes (`[^1]`), strikethrough (`~~text~~`), fenced code, and links.

## Rules for a readable report

1. Put the result in the first paragraph. The reader must know the outcome before the details.
2. Use one `#` heading for the title. Use `##` for each section. The sidebar shows the headings as an outline, so each heading must say what the section contains.
3. Use color for status only. Do not use color for decoration.
   - `green`: passed, done, safe.
   - `red`: failed, broken, dangerous.
   - `orange`: needs attention, flaky, partial.
   - `gray`: secondary detail.
4. Use a tint label for the one status that matters most: `[ready to ship]{.green .bg-green}`.
5. Use `==highlight==` for the number or the phrase that the reader must not miss. Use it one or two times in a file.
6. Use an alert box for information that changes what the reader does. Use `WARNING` or `CAUTION` for a risk, `TIP` for a better method, and `NOTE` for context. Do not put more than one alert in a section.
7. Use a table for results that have the same fields. Put the status in color in its cell: `| Unit | [412 passed]{.green} |`.
8. Use a task list for the steps that remain. Mark the completed steps with `[x]`.
9. Use a footnote for a detail that interrupts the sentence.
10. Use a theme class, not `color=`. A theme color changes with the light theme and the dark theme. An exact color does not.

## Links between files

A relative link to a different Markdown file opens that file in the app: `[the design notes](design.md)`. The sidebar lists the Markdown files in the same directory. For a report in more than one file, put the files in one directory and link them from the first file.

## Limits

- The app does not show raw HTML. Do not write `<span>`, `<br>`, `<details>`, or `<img>`.
- A span can only have the classes in the table above. The app ignores other classes.
- The app shows an image only if its file is in the directory of the document, or below it: `![Chart](figures/chart.png)`. Use a relative path. The file types are PNG, JPEG, GIF, WebP, and SVG.
- The app does not show an image that has a web address, an absolute path, or a path with `../`. Copy the file into the directory of the document.
- Code blocks have no syntax color.
- A backslash before `[` does not stop a span. Write `[x]` and `{.y}` apart if the text needs the two literally.

## Show the file to the user

On macOS, this command opens the file in the app:

```sh
open -a Printroom report.md
```

The view updates when the file changes on the disk. Write the file first, open it, then continue to edit it: the user sees each change.

## Example

```markdown
# Checkout service: release 2.4 readiness

Release 2.4 is [ready to ship]{.green .bg-green} after one open item. The load test passed at ==1,200 requests per second==.

> [!WARNING]
> The database migration locks the `orders` table for about 40 seconds.

## Test results

| Suite | Result | Notes |
| --- | --- | --- |
| Unit | [412 passed]{.green} | |
| End to end | [1 flaky]{.orange} | Timeout in the coupon flow |

## Before the release

- [x] Merge the retry fix
- [ ] Find the cause of the flaky coupon test
```
