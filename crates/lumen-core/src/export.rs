mod packages;
use super::{Kind, Project, invalid, publication::spoken};
use crate::compile::Settings;
use base64::prelude::*;
pub use packages::{docx, epub};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

impl Project {
    pub fn shooting_copy(&self) -> io::Result<String> {
        if self.kind != Kind::YoutubeScript {
            return Err(invalid("Choose a script to export a shooting copy."));
        }
        let title = escape(&self.title);
        let mut html = format!(
            r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title><style>
body{{font:17px/1.5 system-ui;margin:2rem auto;max-width:60rem;padding:0 1rem}}section{{border-top:1px solid #aaa;break-inside:avoid}}
section div{{display:grid;grid-template-columns:1fr 1fr;gap:2rem}}p{{white-space:pre-wrap;overflow-wrap:anywhere}}
figure{{margin:1rem 0}}img{{max-width:100%;max-height:22rem}}figcaption{{font-size:.85em}}
</style><h1>{title}</h1>"#
        );
        for draft in &self.drafts {
            html.push_str(&format!(
                "<section><h2>{}</h2><div><p>{}</p><aside><p>{}</p>",
                escape(&draft.title),
                escape(&spoken(&draft.text)),
                escape(draft.shot_notes.as_deref().unwrap_or(""))
            ));
            for image in &draft.visuals {
                let format = &image.format;
                let bytes = fs::read(image.path(&self.root)?)?;
                let signature: &[u8] = if format == "png" {
                    b"\x89PNG\r\n\x1a\n"
                } else {
                    b"\xff\xd8\xff"
                };
                if !bytes.starts_with(signature) {
                    return Err(invalid(format!(
                        "Invalid reference image “{}”.",
                        image.name
                    )));
                }
                let name = escape(&image.name);
                let encoded = BASE64_STANDARD.encode(bytes);
                html.push_str(&format!(r#"<figure><img src="data:image/{format};base64,{encoded}" alt="{name}"><figcaption>{name}</figcaption></figure>"#));
            }
            html.push_str("</aside></div></section>");
        }
        Ok(html + "</html>")
    }
}

pub fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut pending =
        tempfile::NamedTempFile::new_in(path.parent().ok_or_else(|| invalid("Choose a file."))?)?;
    pending.write_all(bytes)?;
    pending.as_file().sync_all()?;
    pending.persist_noclobber(path).map_err(|e| {
        if e.error.kind() == io::ErrorKind::AlreadyExists {
            invalid("That file already exists. Choose a new name.")
        } else {
            e.error
        }
    })?;
    Ok(())
}

fn browser() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let paths = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
    ]
    .map(PathBuf::from);
    #[cfg(target_os = "windows")]
    let paths = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(std::env::var_os)
        .flat_map(|dir| {
            [
                "Google/Chrome/Application/chrome.exe",
                "Microsoft/Edge/Application/msedge.exe",
                "Chromium/Application/chrome.exe",
            ]
            .map(|name| Path::new(&dir).join(name))
        });
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let paths = [
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/usr/bin/microsoft-edge",
        "/snap/bin/chromium",
    ]
    .map(PathBuf::from);
    paths.into_iter().find(|p| p.is_file())
}

fn reading_page(markdown: &str, settings: &Settings, starts: &[usize]) -> io::Result<String> {
    // Keep footnotes in one Markdown document. Only generated headings can force a new page.
    let token = uuid::Uuid::new_v4().simple().to_string();
    let mut marked = String::new();
    let mut start = 0;
    for &offset in starts {
        marked.push_str(
            markdown
                .get(start..offset)
                .ok_or_else(|| invalid("Invalid page boundary."))?,
        );
        marked.push_str(&token);
        marked.push_str("\n\n");
        start = offset;
    }
    marked.push_str(&markdown[start..]);
    let html = markdown::to_html_with_options(&marked, &markdown::Options::gfm())
        .map_err(|e| invalid(e.to_string()))?;
    let body = html.replace(&format!("<p>{token}</p>"), "<div class=\"new-page\"></div>");
    if body.contains(&token) {
        return Err(invalid(
            "Check for an unclosed code block before a chapter break.",
        ));
    }
    let paper = if settings.letter { "Letter" } else { "A4" };
    let numbers = if settings.page_numbers {
        "counter(page)"
    } else {
        "none"
    };
    let cover = if settings.title_page {
        "@page :first { @bottom-center { content:none } } body > h1:first-child { padding-top:30%; text-align:center } body > h1:first-child + p { text-align:center; text-indent:0 }"
    } else {
        ""
    };
    let paragraphs = if settings.indent {
        "body > p { margin:0; text-indent:0.5in }"
    } else {
        ""
    };
    let font = settings.typeface.name();
    let points = settings.points;
    let spacing = settings.spacing.factor();
    Ok(format!(
        r#"<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<style>
@page {{ size:{paper}; margin:1in; @bottom-center {{ content:{numbers}; font:10pt sans-serif }} }}
body {{ margin:0; font:{points}pt/{spacing} "{font}",serif; overflow-wrap:anywhere }}
h1,h2,h3 {{ break-after:avoid; line-height:1.25 }} p {{ orphans:3; widows:3 }}
.new-page {{ break-after:page }} hr {{ border:0; text-align:center }} hr:after {{ content:"* * *" }}
a {{ color:inherit }} pre {{ white-space:pre-wrap }} img {{ display:none }}
{paragraphs}
{cover}
</style>{body}"#
    ))
}

pub fn reading_pdf(markdown: &str) -> io::Result<Vec<u8>> {
    formatted_pdf(markdown, &Settings::default(), &[])
}

pub fn formatted_pdf(markdown: &str, settings: &Settings, starts: &[usize]) -> io::Result<Vec<u8>> {
    let browser = browser().ok_or_else(|| invalid("Reading PDF requires Chrome, Edge or Chromium. Markdown export is available without a browser."))?;
    let temp = tempfile::tempdir()?;
    let input = temp.path().join("reading.html");
    fs::write(&input, reading_page(markdown, settings, starts)?)?;
    let url = url::Url::from_file_path(&input).map_err(|_| invalid("Invalid temporary path."))?;
    let pdf = temp.path().join("reading.pdf");
    // Isolate the print job from the writer's browser profile and extensions.
    let mut child = Command::new(browser)
        .args([
            "--headless",
            "--disable-background-networking",
            "--disable-extensions",
            "--no-first-run",
            "--no-pdf-header-footer",
        ])
        .arg(format!(
            "--user-data-dir={}",
            temp.path().join("profile").display()
        ))
        .arg(format!("--print-to-pdf={}", pdf.display()))
        .arg(url.as_str())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "PDF export timed out.",
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    if !status.success() || !pdf.is_file() {
        return Err(invalid("The browser could not create the reading PDF."));
    }
    fs::read(pdf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shooting_copy_matches_swift_and_preserves_silent_beats() {
        let project =
            Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Script"))
                .unwrap();
        assert_eq!(
            project.shooting_copy().unwrap(),
            include_str!("../../../fixtures/Script.html")
        );
    }

    #[test]
    fn export_cannot_replace_an_existing_file() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("Café.md");
        save(&path, b"first").unwrap();
        assert!(save(&path, b"second").is_err());
        assert_eq!(fs::read(path).unwrap(), b"first");
    }

    #[test]
    fn reading_page_escapes_raw_html_and_keeps_footnotes() {
        let page = reading_page(
            "# Tide\n\n<script>alert(1)</script>\n\nBook[^1]\n\n[^1]: Bell",
            &Settings::default(),
            &[],
        )
        .unwrap();
        assert!(!page.contains("<script>"));
        assert!(page.contains("Bell") && page.contains("footnotes"));
    }

    #[test]
    #[ignore = "requires an installed Chromium browser and access to launch it"]
    fn paginated_pdf() {
        let project =
            Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Book"))
                .unwrap();
        let mut settings = Settings::default();
        settings.preset(crate::compile::Style::Submission);
        settings.contents = true;
        settings.author = "A. Writer".into();
        settings.headings = crate::compile::Headings::Numbered;
        let output = project.compile(&settings, None).unwrap();
        let pdf = formatted_pdf(&output.markdown, &settings, &output.page_starts).unwrap();
        if let Some(path) = std::env::var_os("LUMEN_SCREENSHOTS") {
            fs::write(Path::new(&path).join("submission.pdf"), &pdf).unwrap();
        }
        assert_eq!(
            String::from_utf8_lossy(&pdf)
                .matches("/Type /Page\n")
                .count(),
            4
        );
        let pdf = reading_pdf(&include_str!("../../../fixtures/Book.md").repeat(12)).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(
            String::from_utf8_lossy(&pdf)
                .matches("/Type /Page\n")
                .count()
                > 1
        );
    }
}
