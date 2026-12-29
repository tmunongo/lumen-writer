use super::{Kind, Project, invalid, publication::spoken};
use base64::prelude::*;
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

fn reading_page(markdown: &str) -> io::Result<String> {
    let body = markdown::to_html_with_options(markdown, &markdown::Options::gfm())
        .map_err(|e| invalid(e.to_string()))?;
    Ok(format!(
        r#"<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<style>
@page {{ size:A4; margin:24mm; @bottom-center {{ content:counter(page); font:10pt sans-serif }} }}
body {{ font:12pt/1.55 Georgia,serif; overflow-wrap:anywhere }}
h1,h2,h3 {{ break-after:avoid }} p {{ orphans:3; widows:3 }}
a {{ color:inherit }} pre {{ white-space:pre-wrap }} img {{ display:none }}
</style>{body}"#
    ))
}

pub fn reading_pdf(markdown: &str) -> io::Result<Vec<u8>> {
    let browser = browser().ok_or_else(|| invalid("Reading PDF requires Chrome, Edge or Chromium. Markdown export is available without a browser."))?;
    let temp = tempfile::tempdir()?;
    let input = temp.path().join("reading.html");
    fs::write(&input, reading_page(markdown)?)?;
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
        let page =
            reading_page("# Tide\n\n<script>alert(1)</script>\n\nBook[^1]\n\n[^1]: Bell").unwrap();
        assert!(!page.contains("<script>"));
        assert!(page.contains("Bell") && page.contains("footnotes"));
    }

    #[test]
    #[ignore = "requires an installed Chromium browser and access to launch it"]
    fn paginated_pdf() {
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
