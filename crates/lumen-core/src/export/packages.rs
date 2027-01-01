use super::{escape, invalid};
use markdown::mdast::Node;
use std::io::{self, Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

fn package(files: &[(&str, &str)]) -> io::Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for &(name, body) in files {
        if body.chars().any(|c|matches!(c,'\u{0}'..='\u{8}'|'\u{b}'|'\u{c}'|'\u{e}'..='\u{1f}'|'\u{fffe}'|'\u{ffff}')){
            return Err(invalid("Remove invalid XML control characters before export."));
        }
        let mut options = SimpleFileOptions::default();
        if name == "mimetype" {
            options = options.compression_method(zip::CompressionMethod::Stored)
        }
        zip.start_file(name, options)?;
        zip.write_all(body.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}

pub fn epub(text: &str, title: &str) -> io::Result<Vec<u8>> {
    let title = escape(title);
    let id = uuid::Uuid::new_v4();
    let date = jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ");
    let html = markdown::to_html_with_options(text, &markdown::Options::gfm())
        .map_err(|e| invalid(e.to_string()))?;
    if html.contains("<img ") {
        return Err(invalid("Remove inline images before EPUB export."));
    }
    let mut links = String::new();
    let tags = regex::Regex::new("<[^>]*>").unwrap();
    let headings = regex::Regex::new(r"(?s)<h([12])>(.*?)</h[12]>").unwrap();
    let mut number = 0;
    let html = headings.replace_all(&html, |c: &regex::Captures| {
        number += 1;
        let label = tags.replace_all(&c[2], "");
        if !label.trim().is_empty() {
            links.push_str(&format!(
                r#"<li><a href="book.xhtml#section-{number}">{label}</a></li>"#
            ));
        }
        format!(r#"<h{0} id="section-{number}">{1}</h{0}>"#, &c[1], &c[2])
    });
    if links.is_empty() {
        links = format!(r#"<li><a href="book.xhtml">{title}</a></li>"#)
    }
    package(&[
        ("mimetype", "application/epub+zip"),
        (
            "META-INF/container.xml",
            r#"<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
        ),
        (
            "book.opf",
            &format!(
                r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:uuid:{id}</dc:identifier><dc:title>{title}</dc:title><dc:language>en</dc:language><meta property="dcterms:modified">{date}</meta></metadata><manifest><item id="book" href="book.xhtml" media-type="application/xhtml+xml"/><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/></manifest><spine><itemref idref="book"/></spine></package>"#
            ),
        ),
        (
            "nav.xhtml",
            &format!(
                r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><head><title>Contents</title></head><body><nav epub:type="toc"><ol>{links}</ol></nav></body></html>"#
            ),
        ),
        (
            "book.xhtml",
            &format!(
                r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><title>{title}</title></head><body>{html}</body></html>"#
            ),
        ),
    ])
}

fn run(xml: &mut String, text: &str, props: &str) {
    xml.push_str(&format!(
        r#"<w:r><w:rPr>{props}</w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,
        escape(text).replace('\n', "</w:t><w:br/><w:t xml:space=\"preserve\">")
    ));
}

fn render(
    node: &Node,
    xml: &mut String,
    style: &str,
    props: &str,
    prefix: &mut String,
    starts: &[usize],
) -> io::Result<()> {
    let mut paragraph = false;
    let mut style = style.to_owned();
    let mut props = props.to_owned();
    match node {
        Node::Heading(h) => {
            style = format!("Heading{}", h.depth);
            paragraph = true;
        }
        Node::Blockquote(_) => style = "Quote".into(),
        Node::Table(_) => {
            return Err(invalid(
                "Convert Markdown tables to paragraphs before Word export.",
            ));
        }
        Node::Paragraph(_) | Node::Code(_) | Node::ThematicBreak(_) | Node::TableCell(_) => {
            paragraph = true
        }
        Node::List(list) => {
            for (i, item) in list.children.iter().enumerate() {
                let mut bullet = if list.ordered {
                    format!("{}. ", list.start.unwrap_or(1) as usize + i)
                } else {
                    "• ".into()
                };
                render(item, xml, "ListParagraph", &props, &mut bullet, starts)?;
            }
            return Ok(());
        }
        Node::Strong(_) => props.push_str("<w:b/>"),
        Node::Emphasis(_) => props.push_str("<w:i/>"),
        Node::Delete(_) => props.push_str("<w:strike/>"),
        Node::Break(_) => xml.push_str("<w:r><w:br/></w:r>"),
        Node::Text(t) => run(xml, &t.value, &props),
        Node::InlineCode(t) => run(xml, &t.value, &props),
        Node::FootnoteReference(t) => run(xml, &format!("[{}]", t.identifier), &props),
        Node::FootnoteDefinition(t) => *prefix = format!("[{}] ", t.identifier),
        Node::Image(_) | Node::ImageReference(_) => {
            return Err(invalid("Remove inline images before Word export."));
        }
        Node::Html(_) => return Err(invalid("Remove raw HTML before Word export.")),
        Node::Definition(t) => {
            xml.push_str("<w:p>");
            run(xml, &format!("[{}] {}", t.identifier, t.url), &props);
            xml.push_str("</w:p>");
        }
        _ => {}
    }
    if paragraph {
        xml.push_str(&format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>"#));
        if node
            .position()
            .is_some_and(|p| starts.contains(&p.start.offset))
        {
            xml.push_str("<w:pageBreakBefore/>")
        }
        xml.push_str("</w:pPr>");
        if !prefix.is_empty() {
            run(xml, prefix, "");
            prefix.clear()
        }
        match node {
            Node::Code(t) => run(xml, &t.value, &props),
            Node::ThematicBreak(_) => run(xml, "* * *", ""),
            _ => {}
        }
    }
    for child in node.children().into_iter().flatten() {
        render(child, xml, &style, &props, prefix, starts)?
    }
    if let Node::Link(link) = node {
        run(xml, &format!(" ({})", link.url), "")
    }
    if paragraph {
        xml.push_str("</w:p>")
    }
    Ok(())
}

pub fn docx(text: &str, starts: &[usize]) -> io::Result<Vec<u8>> {
    let tree = markdown::to_mdast(text, &markdown::ParseOptions::gfm())
        .map_err(|e| invalid(e.to_string()))?;
    let mut body = String::new();
    render(&tree, &mut body, "Normal", "", &mut String::new(), starts)?;
    let mut styles = String::from(
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
    );
    for (id, name, props) in [
        ("Quote", "Quote", "<w:i/>"),
        ("ListParagraph", "List Paragraph", ""),
    ] {
        styles.push_str(&format!(r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{name}"/><w:basedOn w:val="Normal"/><w:rPr>{props}</w:rPr></w:style>"#))
    }
    for level in 1..=6 {
        styles.push_str(&format!(r#"<w:style w:type="paragraph" w:styleId="Heading{level}"><w:name w:val="heading {level}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:keepNext/><w:outlineLvl w:val="{}"/></w:pPr><w:rPr><w:b/><w:sz w:val="{}"/></w:rPr></w:style>"#,level-1,40-level*3));
    }
    let ns = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    package(&[
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#,
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#,
        ),
        (
            "word/styles.xml",
            &format!(r#"<w:styles xmlns:w="{ns}">{styles}</w:styles>"#),
        ),
        (
            "word/document.xml",
            &format!(r#"<w:document xmlns:w="{ns}"><w:body>{body}</w:body></w:document>"#),
        ),
    ])
}

#[test]
fn publication_packages() {
    use std::io::Read;
    for (bytes, path, expected) in [
        (
            docx("## A & **B**", &[0]).unwrap(),
            "word/document.xml",
            "Heading2",
        ),
        (
            epub("## A & **B**", "Book").unwrap(),
            "book.xhtml",
            "<strong>B</strong>",
        ),
    ] {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut xml = String::new();
        zip.by_name(path).unwrap().read_to_string(&mut xml).unwrap();
        assert!(xml.contains(expected) && xml.contains("A &amp; "));
        if path == "book.xhtml" {
            assert!(xml.contains(r#"id="section-1""#));
            let mut nav = String::new();
            zip.by_name("nav.xhtml")
                .unwrap()
                .read_to_string(&mut nav)
                .unwrap();
            assert!(nav.contains(r#"href="book.xhtml#section-1">A &amp; B</a>"#));
            let first = zip.by_index(0).unwrap();
            assert_eq!(first.name().unwrap(), "mimetype");
            assert_eq!(first.compression(), zip::CompressionMethod::Stored);
        } else {
            assert!(xml.contains("<w:pageBreakBefore/>") && xml.contains("<w:b/>"));
        }
    }
}
