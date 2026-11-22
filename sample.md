# Printroom sample {.blue}

This file shows each element that Printroom can show. Open it with `open -a Printroom sample.md`.

## Color and style

A span of text can be [red]{.red}, [green]{.green}, [blue]{.blue}, or [purple]{.purple}.
A span can have a tint behind it: [passed]{.green .bg-green} or [failed]{.red .bg-red}.
A span can use an exact color: [custom]{color=#e6399b} or [reversed]{color=white bg=#1a5fb4}.
A span can contain other styles: [this is **bold** and *italic*]{.orange}.

Use ==highlight== for the words that the reader must not miss.

### A colored heading {.purple}

## Alerts

> [!NOTE]
> A note gives information that helps the reader.

> [!TIP]
> A tip gives a better method.

> [!WARNING]
> A warning tells the reader about a risk.

> [!CAUTION]
> A caution tells the reader about possible damage.

## Standard Markdown

| Check        | Result                   | Time  |
| ------------ | ------------------------ | ----- |
| Unit tests   | [pass]{.green}           | 12 s  |
| Lint         | [pass]{.green}           | 3 s   |
| Integration  | [2 failures]{.red}       | 48 s  |

- [x] Read the file
- [x] Show the outline
- [ ] Export to docx

```rust
fn main() {
    println!("Code blocks keep their spaces.");
}
```

> A block quote is for text from a different source.

A footnote gives a detail that does not belong in the sentence.[^1]

See the [README](README.md) for the procedures, or go to <https://commonmark.org>.

[^1]: This is the footnote text.
