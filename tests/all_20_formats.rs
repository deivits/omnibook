mod fixtures;

use omnibook::formats::{detect_format, external_tool_status, open_book, render_visual_page};
use omnibook::model::{BookError, BookFormat, ViewMode};

use fixtures::binary_books::{
    make_azw3, make_doc, make_doc_with_encoding, make_huffcdic_mobi, make_kfx_ion, make_lit,
    make_mobi, make_mobi_record0, make_palmdb, make_pdb_ztxt, make_pdf, make_rtf,
};
use fixtures::{
    assert_temp_file_readable, make_cbr_archive, make_cbz, make_djvu, make_docx, make_epub,
    make_fb2, make_minimal_djvu_bytes, make_odt, make_xps, TempWorkDir,
};

#[test]
fn opens_all_20_formats_and_verifies_content() {
    let work = TempWorkDir::new("omnibook_all20");

    let epub_path = work.write(
        "book.epub",
        &make_epub("SENTINEL_EPUB_A", "SENTINEL_EPUB_B"),
    );
    let pdf_path = work.write("book.pdf", &make_pdf("SENTINEL_PDF_TEXT"));
    let azw_path = work.write(
        "book.azw",
        &make_mobi("AZW Libro", "Autor AZW", "<p>SENTINEL_AZW</p>", 0),
    );
    let azw3_path = work.write(
        "book.azw3",
        &make_azw3("AZW3 Libro", "Autor KF8", "<p>SENTINEL_AZW3_KF8</p>"),
    );
    let kfx_path = work.write(
        "book.kfx",
        &make_kfx_ion("KFX Libro", "Autor KFX", "SENTINEL_KFX_ION"),
    );
    let mobi_path = work.write(
        "book.mobi",
        &make_mobi("MOBI Libro", "Autor MOBI", "<p>SENTINEL_MOBI</p>", 0),
    );
    let fb2_path = work.write("book.fb2", &make_fb2("SENTINEL_FB2_BODY"));
    let djvu_path = make_djvu(&work, "book.djvu", "SENTINEL_DJVU_TEXT");
    let html_path = work.write(
        "book.html",
        b"<html><head><title>HTML Libro</title></head><body><p>SENTINEL_HTML</p></body></html>",
    );
    let htm_path = work.write(
        "book.htm",
        b"<html><head><title>HTM Libro</title></head><body><p>SENTINEL_HTM</p></body></html>",
    );
    let txt_path = work.write(
        "book.txt",
        b"Chapter 1\n\nSENTINEL_TXT_1\n\nChapter 2\n\nSENTINEL_TXT_2",
    );
    let rtf_path = work.write(
        "book.rtf",
        &make_rtf("RTF Libro", "Autor RTF", "SENTINEL_RTF"),
    );
    let doc_path = work.write("book.doc", &make_doc("SENTINEL_DOC_CFBF", false));
    let docx_path = work.write("book.docx", &make_docx("SENTINEL_DOCX"));
    let odt_path = work.write("book.odt", &make_odt("SENTINEL_ODT"));
    let cbr_path = make_cbr_archive(&work, "comic.cbr");
    let cbz_path = work.write("comic.cbz", &make_cbz());
    let xps_path = work.write("book.xps", &make_xps("SENTINEL_XPS"));
    let lit_path = work.write("book.lit", &make_lit("LIT Libro", "SENTINEL_LIT"));
    let pdb_path = work.write("book.pdb", &make_pdb_ztxt("PDB Libro", "SENTINEL_PDB_ZTXT"));

    let text_cases = [
        (&epub_path, BookFormat::Epub, "SENTINEL_EPUB_A"),
        (&azw_path, BookFormat::Azw, "SENTINEL_AZW"),
        (&azw3_path, BookFormat::Azw3, "SENTINEL_AZW3_KF8"),
        (&kfx_path, BookFormat::Kfx, "SENTINEL_KFX_ION"),
        (&mobi_path, BookFormat::Mobi, "SENTINEL_MOBI"),
        (&fb2_path, BookFormat::Fb2, "SENTINEL_FB2_BODY"),
        (&html_path, BookFormat::Html, "SENTINEL_HTML"),
        (&htm_path, BookFormat::Htm, "SENTINEL_HTM"),
        (&txt_path, BookFormat::Txt, "SENTINEL_TXT_2"),
        (&rtf_path, BookFormat::Rtf, "SENTINEL_RTF"),
        (&doc_path, BookFormat::Doc, "SENTINEL_DOC_CFBF"),
        (&docx_path, BookFormat::Docx, "SENTINEL_DOCX"),
        (&odt_path, BookFormat::Odt, "SENTINEL_ODT"),
        (&xps_path, BookFormat::Xps, "SENTINEL_XPS"),
        (&lit_path, BookFormat::Lit, "SENTINEL_LIT"),
        (&pdb_path, BookFormat::Pdb, "SENTINEL_PDB_ZTXT"),
    ];

    for (path, expected_fmt, sentinel) in text_cases {
        assert_temp_file_readable(path);
        let book = open_book(path).unwrap_or_else(|e| panic!("failed {expected_fmt:?}: {e}"));
        assert_eq!(book.format, expected_fmt);
        assert_eq!(book.preferred_view, ViewMode::ReflowText);
        let full = book.full_plain_text();
        assert!(
            full.contains(sentinel),
            "missing '{sentinel}' in {expected_fmt:?}, got: {full}"
        );
    }

    // PDF: check text layer + visual page rendering
    let pdf_book = open_book(&pdf_path).expect("open pdf");
    assert_eq!(pdf_book.format, BookFormat::Pdf);
    assert!(pdf_book.full_plain_text().contains("SENTINEL_PDF_TEXT"));
    assert_eq!(pdf_book.visual_pages.len(), 1);
    let pdf_img = render_visual_page(&pdf_book.visual_pages[0].source, 72).expect("render pdf");
    assert!(pdf_img.width > 0 && pdf_img.height > 0);
    assert_eq!(
        pdf_img.rgba.len(),
        (pdf_img.width * pdf_img.height * 4) as usize
    );

    // DjVu: check visual pages + rendering via ddjvu
    let djvu_book = open_book(&djvu_path).expect("open djvu");
    assert_eq!(djvu_book.format, BookFormat::DjVu);
    assert_eq!(djvu_book.visual_pages.len(), 1);
    let djvu_img = render_visual_page(&djvu_book.visual_pages[0].source, 72).expect("render djvu");
    assert!(djvu_img.width > 0 && djvu_img.height > 0);

    // CBZ & CBR: check visual pages + natural ordering + non-zero dimensions
    let cbz_book = open_book(&cbz_path).expect("open cbz");
    assert_eq!(cbz_book.format, BookFormat::Cbz);
    assert_eq!(cbz_book.preferred_view, ViewMode::VisualPages);
    assert_eq!(cbz_book.visual_pages.len(), 2);
    let cbz_p1 = render_visual_page(&cbz_book.visual_pages[0].source, 96).expect("cbz p1");
    let cbz_p2 = render_visual_page(&cbz_book.visual_pages[1].source, 96).expect("cbz p2");
    assert_eq!((cbz_p1.width, cbz_p1.height), (6, 4)); // page_2.png sorted before page_10.png
    assert_eq!((cbz_p2.width, cbz_p2.height), (8, 5));

    let cbr_book = open_book(&cbr_path).expect("open cbr");
    assert_eq!(cbr_book.format, BookFormat::Cbr);
    assert_eq!(cbr_book.preferred_view, ViewMode::VisualPages);
    assert_eq!(cbr_book.visual_pages.len(), 2);
    let cbr_p1 = render_visual_page(&cbr_book.visual_pages[0].source, 96).expect("cbr p1");
    assert!(cbr_p1.width > 0 && cbr_p1.height > 0);
}

#[test]
fn rejects_drm_protected_books_with_clear_error() {
    let work = TempWorkDir::new("omnibook_drm");
    let enc_mobi = work.write("locked.mobi", &make_mobi("Locked", "Author", "<p>x</p>", 2));
    let enc_kfx = work.write("locked.kfx", b"\xEA DRMION\x00\x01encrypted_payload");
    let enc_doc = work.write("locked.doc", &make_doc("SECRET", true));

    assert!(matches!(
        open_book(&enc_mobi),
        Err(BookError::DrmProtected { .. })
    ));
    assert!(matches!(
        open_book(&enc_kfx),
        Err(BookError::DrmProtected { .. })
    ));
    assert!(matches!(
        open_book(&enc_doc),
        Err(BookError::DrmProtected { .. })
    ));
}

#[test]
fn searches_across_chapters_and_decodes_huffcdic_and_magic_bytes() {
    let work = TempWorkDir::new("omnibook_extra");
    let epub_path = work.write(
        "search.epub",
        &make_epub(
            "Astrolabio en capítulo uno",
            "Otro astrolabio en capítulo dos",
        ),
    );
    let book = open_book(&epub_path).expect("open epub");
    let hits = book.search("astrolabio");
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].chapter_index, 0);
    assert_eq!(hits[1].chapter_index, 1);

    let huff_path = work.write(
        "huff.mobi",
        &make_huffcdic_mobi("Huff Book", "SENTINEL_HUFFCDIC"),
    );
    let huff_book = open_book(&huff_path).expect("open huffcdic mobi");
    assert!(huff_book.full_plain_text().contains("SENTINEL_HUFFCDIC"));

    let palmdoc_pdb = work.write(
        "palmdoc.pdb",
        &make_palmdb(
            "PalmDoc",
            b"TEXt",
            b"REAd",
            &[
                &[0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0],
                b"SENTINEL_PALMDOC",
            ],
        ),
    );
    assert!(open_book(&palmdoc_pdb)
        .expect("open palmdoc pdb")
        .full_plain_text()
        .contains("SENTINEL_PALMDOC"));

    // Magic-byte sniffing without file extension
    let no_ext = work.file("unknown_blob");
    assert_eq!(
        detect_format(&no_ext, &make_pdf("x")),
        Some(BookFormat::Pdf)
    );
    assert_eq!(
        detect_format(&no_ext, &make_epub("a", "b")),
        Some(BookFormat::Epub)
    );
    assert_eq!(
        detect_format(&no_ext, &make_docx("a")),
        Some(BookFormat::Docx)
    );
    assert_eq!(
        detect_format(&no_ext, &make_odt("a")),
        Some(BookFormat::Odt)
    );
    assert_eq!(
        detect_format(&no_ext, &make_xps("a")),
        Some(BookFormat::Xps)
    );
    assert_eq!(detect_format(&no_ext, &make_cbz()), Some(BookFormat::Cbz));
    assert_eq!(
        detect_format(&no_ext, &make_doc("a", false)),
        Some(BookFormat::Doc)
    );
    assert_eq!(
        detect_format(&no_ext, &make_lit("t", "a")),
        Some(BookFormat::Lit)
    );
    assert_eq!(
        detect_format(&no_ext, &make_kfx_ion("t", "a", "b")),
        Some(BookFormat::Kfx)
    );

    let tools = external_tool_status();
    assert_eq!(tools.len(), 9);
}

#[test]
fn parses_metadata_unicode_lz77_cp1252_and_djvu_txta_edges() {
    let work = TempWorkDir::new("omnibook_edges");

    let fb2_path = work.write("meta.fb2", &make_fb2("Contenido FB2"));
    let fb2 = open_book(&fb2_path).expect("open fb2");
    assert_eq!(fb2.metadata.title, "Crónica FB2");
    assert_eq!(fb2.metadata.author.as_deref(), Some("Ada Lovelace"));
    assert_eq!(fb2.metadata.language.as_deref(), Some("es"));
    assert_eq!(fb2.visual_pages.len(), 1);
    let cover = render_visual_page(&fb2.visual_pages[0].source, 96).expect("fb2 cover");
    assert_eq!((cover.width, cover.height), (4, 4));

    let rtf_bytes = br"{\rtf1\ansi{\info{\title T\u237?tulo RTF}{\author Mart\u237?n}}{\fonttbl{\f0 Arial;}}Espa\u241?a \'e1gil.\par}";
    let rtf_path = work.write("unicode.rtf", rtf_bytes);
    let rtf = open_book(&rtf_path).expect("open unicode rtf");
    assert_eq!(rtf.metadata.title, "Título RTF");
    assert_eq!(rtf.metadata.author.as_deref(), Some("Martín"));
    assert!(rtf.full_plain_text().contains("España ágil."));

    let lz77_rec0 = make_mobi_record0(2, 1, 0, "LZ77", "Autor", None);
    let lz77_payload = [
        0x04u8,
        b'H',
        b'o',
        b'l',
        b'a',
        0xC0 | b'M',
        b'u',
        b'n',
        b'd',
        b'o',
    ];
    let lz77_path = work.write(
        "lz77.mobi",
        &make_palmdb("LZ77", b"BOOK", b"MOBI", &[&lz77_rec0, &lz77_payload]),
    );
    let lz77_book = open_book(&lz77_path).expect("open lz77 mobi");
    assert!(lz77_book.full_plain_text().contains("Hola Mundo"));

    let doc_cp1252 = work.write(
        "cp1252.doc",
        &make_doc_with_encoding("SENTINEL_DOC_CP1252", false, true),
    );
    assert!(open_book(&doc_cp1252)
        .expect("open cp1252 doc")
        .full_plain_text()
        .contains("SENTINEL_DOC_CP1252"));

    let djvu_txta_bytes = make_minimal_djvu_bytes("SENTINEL_DJVU_TXTA");
    let djvu_txta_path = work.write("txta.djvu", &djvu_txta_bytes);
    let djvu_txta = open_book(&djvu_txta_path).expect("open txta djvu");
    assert!(djvu_txta.full_plain_text().contains("SENTINEL_DJVU_TXTA"));

    let no_ext = work.file("sniff_blob");
    assert_eq!(
        detect_format(&no_ext, &djvu_txta_bytes),
        Some(BookFormat::DjVu)
    );
    assert_eq!(detect_format(&no_ext, rtf_bytes), Some(BookFormat::Rtf));
    assert_eq!(
        detect_format(&no_ext, &make_mobi("M", "A", "<p>x</p>", 0)),
        Some(BookFormat::Mobi)
    );
    assert_eq!(
        detect_format(&no_ext, &make_fb2("x")),
        Some(BookFormat::Fb2)
    );
    assert_eq!(
        detect_format(&no_ext, b"<!DOCTYPE html><html><body>x</body></html>"),
        Some(BookFormat::Html)
    );
}
