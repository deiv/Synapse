use comrak::{markdown_to_html, ComrakOptions};
use scraper::Html;
use text_splitter::MarkdownSplitter;

#[derive(Debug)]
pub enum Error {
    CloseDelimiterNotFound(),
}

pub fn generate_text_chunks(markdown: String, max_chunk_size : usize) 
    -> Result<Vec<String>, Box<dyn std::error::Error>> {

    // TODO: add the frontmatter to every chunk (tags should be in the LMM context)
    let (frontmatter, content) = split_frontmatter(&markdown).unwrap();
    let splitter = MarkdownSplitter::new(max_chunk_size);
    let chunks: Vec<String> = splitter
        .chunks(&content)
        .map(|m| clean_markdown(m).unwrap())
        .collect();

    Ok(chunks)
}

fn split_frontmatter(content: &String) -> Result<(Option<&str>, &str), Error> {
    
    let content = content.trim_start();
    let mut lines = LineSpan::new(content);

    let Some(span) = lines.next() else {
        return Ok((None, content));
    };

    let Some(format) = FrontmatterFormat::detect(span.line) else {
        return Ok((None, content));
    };

    let matter_start = match format {
        FrontmatterFormat::Json => span.start, // include opening curly bracket,
        FrontmatterFormat::Toml | FrontmatterFormat::Yaml => span.next_start,
    };

    let closing_delimiter = format.delimiter().1;
    for span in lines {
        if span.line != closing_delimiter {
            continue;
        }
        
        let (matter, body) = match format {
            FrontmatterFormat::Json => (
                &content[matter_start..span.next_start], // include closing curly bracket
                &content[span.next_start..],
            ),
            FrontmatterFormat::Toml | FrontmatterFormat::Yaml => (
                &content[matter_start..span.start], // exclude closing delimiter
                &content[span.next_start..],
            ),
        };
        
        return Ok((Some(matter), body));
    }
    
    Err(Error::CloseDelimiterNotFound())
}

fn clean_markdown(markdown: &str) -> Result<String, Box<dyn std::error::Error>> {

    let html = markdown_to_html(&markdown, &ComrakOptions::default());
    let document = Html::parse_document(&html);
    let cleaned_text = document.root_element().text().collect::<Vec<_>>().join(" ");
    let cleaned_text = cleaned_text.split_whitespace().collect::<Vec<_>>().join(" ");

    Ok(cleaned_text)
}


#[derive(Debug, Clone, Copy, PartialEq)]
enum FrontmatterFormat {
    /// JSON frontmatter, denoted by `{...}`.
    Json,
    /// TOML frontmatter, denoted by `+++...+++`.
    Toml,
    /// YAML frontmatter, denoted by `---...---`.
    Yaml,
}

impl FrontmatterFormat {
    const VARIANTS: [Self; 3] = [Self::Json, Self::Toml, Self::Yaml];

    /// Detects the frontmatter format from the first line of a document.
    fn detect(first_line: &str) -> Option<Self> {
        Self::VARIANTS
            .into_iter()
            .find(|&variant| first_line == variant.delimiter().0)
    }

    fn delimiter(&self) -> (&'static str, &'static str) {
        match self {
            Self::Json => ("{", "}"),
            Self::Toml => ("+++", "+++"),
            Self::Yaml => ("---", "---"),
        }
    }
}

struct LineSpan<'a> {
    pub start: usize,
    pub next_start: usize,
    pub line: &'a str,
}

impl<'a> LineSpan<'a> {
    fn new(s: &'a str) -> impl Iterator<Item = LineSpan<'a>> + 'a {
        let bytes = s.as_bytes();
        let mut pos = 0;
        std::iter::from_fn(move || {
            if pos >= bytes.len() {
                return None;
            }
            let start = pos;
            let mut i = start;
            while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
            }
            let line_end = i;
            if i < bytes.len() && bytes[i] == b'\r' {
                i += 1;
                if i < bytes.len() && bytes[i] == b'\n' {
                    i += 1;
                }
            } else if i < bytes.len() && bytes[i] == b'\n' {
                i += 1;
            }
            let line = &s[start..line_end];
            let next_start = i;
            pos = i;
            Some(LineSpan {
                start,
                next_start,
                line,
            })
        })
    }
}



