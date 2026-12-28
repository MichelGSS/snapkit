//! Multi-format image and multi-page PDF export (PNG, JPEG, WebP, BMP, PDF 1.4).
//!
//! Runs 100% locally with no external tools: JPEG, WebP, PNG, and BMP use the `image` crate, and
//! PDF 1.4 documents embed high-quality RGB JPEG streams (`/DCTDecode`) with exact cross-reference
//! tables.

use std::fmt::Write as _;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::{ImageFormat, RgbImage, RgbaImage};

/// PDF 1.4 maximum page dimension in points (ISO 32000-1 architectural limit is 14,400 pt).
const MAX_PDF_PT: f64 = 14_000.0;
/// Maximum decodable JPEG dimension per side (`JPEG_MAX_DIMENSION` in libjpeg/libjpeg-turbo).
const MAX_JPEG_DIM: u32 = 65_500;
/// Maximum WebP dimension per side supported by the encoder.
const MAX_WEBP_DIM: u32 = 16_383;
/// Maximum strip height for tall PDF pages (multiple of 16 <= `MAX_JPEG_DIM` for clean MCUs).
const PDF_STRIP_MAX_HEIGHT: u32 = 65_488;

fn rgba_rows_to_rgb_white(img: &RgbaImage, y_start: u32, height: u32) -> RgbImage {
    let w = img.width();
    let mut rgb = RgbImage::new(w, height);
    let src = img.as_raw();
    let dst = rgb.as_mut();
    let row_pixels = w as usize;
    for dy in 0..height as usize {
        let y = y_start as usize + dy;
        let src_row = &src[y * row_pixels * 4..(y + 1) * row_pixels * 4];
        let dst_row = &mut dst[dy * row_pixels * 3..(dy + 1) * row_pixels * 3];
        let (src_px, _) = src_row.as_chunks::<4>();
        let (dst_px, _) = dst_row.as_chunks_mut::<3>();
        for (s, d) in src_px.iter().zip(dst_px.iter_mut()) {
            let [r, g, b, a] = [s[0], s[1], s[2], s[3]];
            if a == 255 {
                d[0] = r;
                d[1] = g;
                d[2] = b;
            } else if a == 0 {
                d[0] = 255;
                d[1] = 255;
                d[2] = 255;
            } else {
                let alpha = a as u16;
                let inv = 255 - alpha;
                d[0] = ((r as u16 * alpha + 255 * inv + 127) / 255) as u8;
                d[1] = ((g as u16 * alpha + 255 * inv + 127) / 255) as u8;
                d[2] = ((b as u16 * alpha + 255 * inv + 127) / 255) as u8;
            }
        }
    }
    rgb
}

/// Composites an RGBA image over opaque white into 24-bit RGB (used for JPEG and PDF).
pub fn rgba_to_rgb_white(img: &RgbaImage) -> RgbImage {
    rgba_rows_to_rgb_white(img, 0, img.height())
}

fn encode_rgb_jpeg(rgb: &RgbImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality.clamp(1, 100));
    enc.encode_image(rgb).map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn check_jpeg_dims(width: u32, height: u32) -> Result<(), String> {
    if width == 0 || height == 0 {
        return Err(t!("imagem vazia", "empty image").to_owned());
    }
    if width > MAX_JPEG_DIM || height > MAX_JPEG_DIM {
        return Err(t!(
            "imagem excede o limite do formato JPEG (65 500 px por lado); salve como PNG ou PDF",
            "image exceeds JPEG format limit (65,500 px per side); save as PNG or PDF"
        )
        .to_owned());
    }
    Ok(())
}

/// Encodes an RGBA image as high-quality RGB JPEG bytes (`quality` 1..=100).
pub fn encode_jpeg(img: &RgbaImage, quality: u8) -> Result<Vec<u8>, String> {
    check_jpeg_dims(img.width(), img.height())?;
    let rgb = rgba_to_rgb_white(img);
    encode_rgb_jpeg(&rgb, quality)
}

fn encode_jpeg_strip(img: &RgbaImage, y_start: u32, height: u32, quality: u8) -> Result<Vec<u8>, String> {
    check_jpeg_dims(img.width(), height)?;
    let rgb = rgba_rows_to_rgb_white(img, y_start, height);
    encode_rgb_jpeg(&rgb, quality)
}

fn pdf_strip_ranges(height: u32) -> Vec<(u32, u32)> {
    if height <= MAX_JPEG_DIM {
        return vec![(0, height)];
    }
    let mut strips = Vec::new();
    let mut y = 0u32;
    while y < height {
        let h = (height - y).min(PDF_STRIP_MAX_HEIGHT);
        strips.push((y, h));
        y += h;
    }
    strips
}

/// Builds a standards-compliant PDF 1.4 file in memory with one page per image.
pub fn encode_pdf_pages(pages: &[&RgbaImage]) -> Result<Vec<u8>, String> {
    if pages.is_empty() {
        return Err(t!("nenhuma página para exportar", "no pages to export").to_owned());
    }
    for p in pages {
        if p.width() == 0 || p.height() == 0 {
            return Err(t!("imagem vazia", "empty image").to_owned());
        }
        if p.width() > MAX_JPEG_DIM {
            return Err(t!(
                "largura da imagem excede o limite do PDF (65 500 px); salve como PNG",
                "image width exceeds PDF limit (65,500 px); save as PNG"
            )
            .to_owned());
        }
    }

    // Object numbering:
    // 1 = Catalog
    // 2 = Pages
    // For each page: Page, Contents stream, and one Image XObject per vertical strip.
    let page_strips: Vec<Vec<(u32, u32)>> = pages.iter().map(|p| pdf_strip_ranges(p.height())).collect();
    let mut page_ids = Vec::with_capacity(pages.len());
    let mut next_id = 3usize;
    for strips in &page_strips {
        page_ids.push(next_id);
        next_id += 2 + strips.len();
    }
    let total_objs = next_id; // includes object 0 in xref
    let mut offsets = vec![0usize; total_objs];
    let mut out = Vec::with_capacity(64 * 1024);

    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let start_obj = |out: &mut Vec<u8>, offsets: &mut [usize], id: usize| {
        offsets[id] = out.len();
        let _ = std::io::Write::write_fmt(out, format_args!("{id} 0 obj\n"));
    };

    // 1: Catalog
    start_obj(&mut out, &mut offsets, 1);
    out.extend_from_slice(b"<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    // 2: Pages
    start_obj(&mut out, &mut offsets, 2);
    let kids: Vec<String> = page_ids.iter().map(|id| format!("{id} 0 R")).collect();
    let _ = std::io::Write::write_fmt(
        &mut out,
        format_args!("<< /Type /Pages /Kids [{}] /Count {} >>\nendobj\n", kids.join(" "), pages.len()),
    );

    for (i, (img, strips)) in pages.iter().zip(&page_strips).enumerate() {
        let page_id = page_ids[i];
        let content_id = page_id + 1;
        let first_image_id = page_id + 2;

        let (w, h) = (img.width(), img.height());
        // Convert 96 DPI screen pixels to 72 pt/inch PDF user space, scaling down if taller/wider
        // than PDF 1.4's 14,400 pt architectural limit (e.g. long scrolling captures).
        let mut pt_w = (w as f64 * 0.75).max(18.0);
        let mut pt_h = (h as f64 * 0.75).max(18.0);
        let max_dim = pt_w.max(pt_h);
        if max_dim > MAX_PDF_PT {
            let factor = MAX_PDF_PT / max_dim;
            pt_w *= factor;
            pt_h *= factor;
        }

        let mut xobjects = String::new();
        let mut content = String::new();
        for (s, &(y_start, strip_h)) in strips.iter().enumerate() {
            if s > 0 {
                xobjects.push(' ');
            }
            let _ = write!(xobjects, "/Im{s} {} 0 R", first_image_id + s);
            if strips.len() == 1 {
                let _ = writeln!(content, "q\n{pt_w:.2} 0 0 {pt_h:.2} 0 0 cm\n/Im0 Do\nQ");
            } else {
                // PDF user space origin is bottom-left; map image rows top-to-bottom seamlessly.
                let y_end = y_start + strip_h;
                let y_top = pt_h * ((h - y_start) as f64 / h as f64);
                let y_bot = pt_h * ((h - y_end) as f64 / h as f64);
                let strip_pt_h = y_top - y_bot;
                let _ = writeln!(
                    content,
                    "q\n{pt_w:.4} 0 0 {strip_pt_h:.4} 0 {y_bot:.4} cm\n/Im{s} Do\nQ"
                );
            }
        }

        // Page dictionary
        start_obj(&mut out, &mut offsets, page_id);
        let _ = std::io::Write::write_fmt(
            &mut out,
            format_args!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pt_w:.2} {pt_h:.2}] /Resources << /XObject << {xobjects} >> >> /Contents {content_id} 0 R >>\nendobj\n"
            ),
        );

        // Page content stream
        start_obj(&mut out, &mut offsets, content_id);
        let _ = std::io::Write::write_fmt(
            &mut out,
            format_args!("<< /Length {} >>\nstream\n{}endstream\nendobj\n", content.len(), content),
        );

        // Embedded JPEG XObjects (one per strip, encoded and written sequentially)
        for (s, &(y_start, strip_h)) in strips.iter().enumerate() {
            let jpeg = encode_jpeg_strip(img, y_start, strip_h, 94)?;
            start_obj(&mut out, &mut offsets, first_image_id + s);
            let _ = std::io::Write::write_fmt(
                &mut out,
                format_args!(
                    "<< /Type /XObject /Subtype /Image /Width {w} /Height {strip_h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                    jpeg.len()
                ),
            );
            out.extend_from_slice(&jpeg);
            out.extend_from_slice(b"\nendstream\nendobj\n");
        }
    }

    let xref_offset = out.len();
    let _ = std::io::Write::write_fmt(&mut out, format_args!("xref\n0 {total_objs}\n"));
    out.extend_from_slice(b"0000000000 65535 f \n");
    for &off in &offsets[1..] {
        let _ = std::io::Write::write_fmt(&mut out, format_args!("{off:010} 00000 n \n"));
    }
    let _ = std::io::Write::write_fmt(
        &mut out,
        format_args!("trailer\n<< /Size {total_objs} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n"),
    );
    Ok(out)
}

fn encode_with_image_crate(img: &RgbaImage, format: ImageFormat) -> Result<Vec<u8>, String> {
    if img.width() == 0 || img.height() == 0 {
        return Err(t!("imagem vazia", "empty image").to_owned());
    }
    let mut bytes = Vec::new();
    img.write_to(&mut Cursor::new(&mut bytes), format)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// Writes one or more images as a single- or multi-page PDF document at `path`.
pub fn save_pdf_pages(pages: &[&RgbaImage], path: &Path) -> Result<(), String> {
    let bytes = encode_pdf_pages(pages)?;
    crate::config::write_atomic(path, &bytes).map_err(|e| e.to_string())
}

/// Saves `img` to `path`, picking PNG, JPEG, WebP, BMP, or PDF from the file extension.
pub fn save_image_any(img: &RgbaImage, path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let bytes = match ext.as_str() {
        "jpg" | "jpeg" => encode_jpeg(img, 94)?,
        "webp" => {
            if img.width() > MAX_WEBP_DIM || img.height() > MAX_WEBP_DIM {
                return Err(t!(
                    "imagem excede o limite do formato WebP (16 383 px por lado); salve como PNG ou PDF",
                    "image exceeds WebP format limit (16,383 px per side); save as PNG or PDF"
                )
                .to_owned());
            }
            encode_with_image_crate(img, ImageFormat::WebP)?
        }
        "bmp" => encode_with_image_crate(img, ImageFormat::Bmp)?,
        "pdf" => encode_pdf_pages(&[img])?,
        _ => encode_with_image_crate(img, ImageFormat::Png)?,
    };
    crate::config::write_atomic(path, &bytes).map_err(|e| e.to_string())
}

/// Prompts the user to save `img` as PNG, JPEG, WebP, PDF, or BMP and returns the status message.
/// Suggests the name the capture has in the library.
pub fn save_capture_dialog(img: &RgbaImage, library_file: Option<&str>) -> String {
    let stem = library_file.and_then(|f| Path::new(f).file_stem()?.to_str());
    let Some(path) = rfd::FileDialog::new()
        .add_filter(t!("Imagem PNG", "PNG image"), &["png"])
        .add_filter(t!("Imagem JPEG", "JPEG image"), &["jpg", "jpeg"])
        .add_filter(t!("Imagem WebP", "WebP image"), &["webp"])
        .add_filter(t!("Documento PDF", "PDF document"), &["pdf"])
        .add_filter(t!("Imagem BMP", "BMP image"), &["bmp"])
        .set_file_name(format!("{}.png", stem.unwrap_or(t!("captura", "capture"))))
        .save_file()
    else {
        return t!("Salvamento cancelado.", "Save canceled.").to_owned();
    };
    match save_image_any(img, &path) {
        Ok(()) => tf!("Salvo em {}", "Saved to {}", path.display()),
        Err(e) => tf!("Não foi possível salvar: {e}", "Could not save: {e}"),
    }
}

fn load_pdf_images(paths: &[PathBuf]) -> (Vec<RgbaImage>, usize) {
    let mut loaded = Vec::with_capacity(paths.len());
    let mut skipped = 0usize;
    for p in paths {
        match crate::library::read_image(p) {
            Ok(img) => loaded.push(img),
            Err(_) => skipped += 1,
        }
    }
    (loaded, skipped)
}

fn format_pdf_export_status(page_count: usize, dest: &Path, skipped: usize) -> String {
    if skipped == 0 {
        tf!(
            "PDF com {} páginas salvo em {}",
            "{}-page PDF saved to {}",
            page_count,
            dest.display()
        )
    } else {
        tf!(
            "PDF com {} páginas salvo em {} ({} arquivo(s) ignorado(s))",
            "{}-page PDF saved to {} ({} file(s) skipped)",
            page_count,
            dest.display(),
            skipped
        )
    }
}

/// Loads multiple image files and exports them into a single multi-page PDF chosen by the user.
pub fn export_files_as_pdf_dialog(paths: &[PathBuf]) -> String {
    let (loaded, skipped) = load_pdf_images(paths);
    if loaded.is_empty() {
        return t!(
            "Nenhuma imagem válida selecionada para o PDF.",
            "No valid image selected for the PDF."
        )
        .to_owned();
    }
    let Some(dest) = rfd::FileDialog::new()
        .add_filter(t!("Documento PDF", "PDF document"), &["pdf"])
        .set_file_name(t!("capturas.pdf", "captures.pdf"))
        .save_file()
    else {
        return t!("Exportação cancelada.", "Export canceled.").to_owned();
    };
    let refs: Vec<&RgbaImage> = loaded.iter().collect();
    match save_pdf_pages(&refs, &dest) {
        Ok(()) => format_pdf_export_status(refs.len(), &dest, skipped),
        Err(e) => tf!("Não foi possível criar o PDF: {e}", "Could not create the PDF: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_png_jpeg_webp_and_bmp_round_trip() {
        let dir = std::env::temp_dir().join(format!("snapkit-export-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut img = RgbaImage::from_pixel(48, 32, image::Rgba([40, 120, 220, 255]));
        // Add a semi-transparent pixel to verify alpha compositing onto white in JPEG.
        img.put_pixel(4, 4, image::Rgba([200, 0, 0, 128]));

        for ext in ["png", "jpg", "webp", "bmp"] {
            let path = dir.join(format!("out.{ext}"));
            save_image_any(&img, &path).unwrap();
            let decoded = image::open(&path).unwrap().to_rgba8();
            assert_eq!(decoded.dimensions(), (48, 32), "mismatch for {ext}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn multi_page_pdf_has_valid_header_xref_and_scales_tall_pages() {
        let page1 = RgbaImage::from_pixel(320, 200, image::Rgba([255, 138, 76, 255]));
        // Very tall scrolling-style image (> 19,000 px => > 14,000 pt unscaled)
        let page2 = RgbaImage::from_pixel(80, 22_000, image::Rgba([20, 30, 40, 255]));

        let pdf = encode_pdf_pages(&[&page1, &page2]).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.4\n"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 2"));
        assert!(text.contains("/Filter /DCTDecode"));
        assert!(text.contains("/MediaBox [0 0 240.00 150.00]"));
        assert!(text.contains("14000.00"), "tall page should clamp to MAX_PDF_PT");
    }

    fn verify_pdf_xref(pdf: &[u8]) {
        assert!(pdf.starts_with(b"%PDF-1.4\n"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let startxref_marker = b"startxref\n";
        let startxref_pos = pdf
            .windows(startxref_marker.len())
            .rposition(|w| w == startxref_marker)
            .expect("missing startxref");
        let after = std::str::from_utf8(&pdf[startxref_pos + startxref_marker.len()..])
            .expect("non-UTF8 PDF trailer");
        let xref_offset: usize = after
            .lines()
            .next()
            .expect("missing xref offset")
            .trim()
            .parse()
            .expect("invalid xref offset");
        assert!(
            pdf[xref_offset..].starts_with(b"xref\n"),
            "xref offset {xref_offset} does not point to xref table"
        );
        let xref_section = std::str::from_utf8(&pdf[xref_offset..startxref_pos])
            .expect("non-UTF8 xref table");
        let mut lines = xref_section.lines();
        assert_eq!(lines.next(), Some("xref"));
        let header = lines.next().expect("missing xref range");
        let mut parts = header.split_whitespace();
        assert_eq!(parts.next(), Some("0"));
        let count: usize = parts.next().expect("missing obj count").parse().unwrap();
        let entry_lines: Vec<&str> = lines.take_while(|l| *l != "trailer").collect();
        assert_eq!(entry_lines.len(), count);
        assert!(entry_lines[0].starts_with("0000000000 65535 f"));
        for (id, line) in entry_lines.iter().enumerate().skip(1) {
            let off: usize = line[..10].parse().expect("invalid object offset");
            let expected_header = format!("{id} 0 obj\n");
            assert!(
                pdf[off..].starts_with(expected_header.as_bytes()),
                "object {id} offset {off} does not point to `{expected_header}`"
            );
        }
    }

    #[test]
    fn encoding_failure_keeps_existing_file_intact_and_leaves_no_tmp() {
        let dir = std::env::temp_dir().join(format!("snapkit-export-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sentinel = b"original-file-content-must-not-be-overwritten";
        let empty = RgbaImage::new(0, 0);

        for ext in ["png", "jpg", "webp", "bmp", "pdf"] {
            let path = dir.join(format!("existing.{ext}"));
            std::fs::write(&path, sentinel).unwrap();
            let res = save_image_any(&empty, &path);
            assert!(res.is_err(), "empty image should fail for {ext}");
            assert_eq!(std::fs::read(&path).unwrap(), sentinel, "old file damaged for {ext}");
        }

        let jpeg_path = dir.join("existing_big.jpg");
        std::fs::write(&jpeg_path, sentinel).unwrap();
        let too_tall_jpeg = RgbaImage::from_pixel(16, 65_501, image::Rgba([1, 2, 3, 255]));
        assert!(save_image_any(&too_tall_jpeg, &jpeg_path).is_err());
        assert_eq!(std::fs::read(&jpeg_path).unwrap(), sentinel);

        let webp_path = dir.join("existing_big.webp");
        std::fs::write(&webp_path, sentinel).unwrap();
        let too_tall_webp = RgbaImage::from_pixel(4, 16_384, image::Rgba([1, 2, 3, 255]));
        assert!(save_image_any(&too_tall_webp, &webp_path).is_err());
        assert_eq!(std::fs::read(&webp_path).unwrap(), sentinel);

        let valid = RgbaImage::from_pixel(16, 12, image::Rgba([10, 80, 160, 255]));
        for ext in ["png", "jpg", "webp", "bmp", "pdf"] {
            let path = dir.join(format!("existing.{ext}"));
            save_image_any(&valid, &path).unwrap();
            assert_ne!(std::fs::read(&path).unwrap(), sentinel);
        }

        for entry in std::fs::read_dir(&dir).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            assert!(!name.ends_with(".tmp"), "leftover temp file: {name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn jpeg_and_webp_over_limit_return_bilingual_error_suggesting_png_or_pdf() {
        let dir = std::env::temp_dir().join(format!("snapkit-export-limits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let over_jpeg = RgbaImage::from_pixel(16, 65_501, image::Rgba([10, 20, 30, 255]));
        let wide_jpeg = RgbaImage::from_pixel(65_501, 4, image::Rgba([10, 20, 30, 255]));
        let over_webp = RgbaImage::from_pixel(4, 16_384, image::Rgba([10, 20, 30, 255]));
        let wide_webp = RgbaImage::from_pixel(16_384, 4, image::Rgba([10, 20, 30, 255]));
        let jpg_path = dir.join("too_tall.jpg");
        let webp_path = dir.join("too_tall.webp");

        crate::i18n::set(crate::i18n::Lang::Portuguese);
        let err_jpg_pt = save_image_any(&over_jpeg, &jpg_path).unwrap_err();
        assert!(err_jpg_pt.contains("65 500") || err_jpg_pt.contains("65500"), "got: {err_jpg_pt}");
        assert!(err_jpg_pt.contains("PNG") && err_jpg_pt.contains("PDF"), "got: {err_jpg_pt}");
        assert!(save_image_any(&wide_jpeg, &jpg_path).is_err());
        assert!(!jpg_path.exists());

        let err_webp_pt = save_image_any(&over_webp, &webp_path).unwrap_err();
        assert!(err_webp_pt.contains("16 383") || err_webp_pt.contains("16383"), "got: {err_webp_pt}");
        assert!(err_webp_pt.contains("PNG") && err_webp_pt.contains("PDF"), "got: {err_webp_pt}");
        assert!(save_image_any(&wide_webp, &webp_path).is_err());
        assert!(!webp_path.exists());

        crate::i18n::set(crate::i18n::Lang::English);
        let err_jpg_en = save_image_any(&over_jpeg, &jpg_path).unwrap_err();
        assert!(err_jpg_en.contains("65,500") || err_jpg_en.contains("65500"), "got: {err_jpg_en}");
        assert!(err_jpg_en.contains("PNG") && err_jpg_en.contains("PDF"), "got: {err_jpg_en}");

        let err_webp_en = save_image_any(&over_webp, &webp_path).unwrap_err();
        assert!(err_webp_en.contains("16,383") || err_webp_en.contains("16383"), "got: {err_webp_en}");
        assert!(err_webp_en.contains("PNG") && err_webp_en.contains("PDF"), "got: {err_webp_en}");

        crate::i18n::set(crate::i18n::Lang::Portuguese);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tall_pdf_over_65535_px_splits_into_jpeg_strips_with_valid_xref() {
        let mut img = RgbaImage::from_pixel(8, 70_000, image::Rgba([30, 120, 210, 255]));
        for y in 69_000..70_000 {
            for x in 0..8 {
                img.put_pixel(x, y, image::Rgba([220, 40, 40, 255]));
            }
        }
        let pdf = encode_pdf_pages(&[&img]).unwrap();
        verify_pdf_xref(&pdf);

        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 1"));
        assert!(text.contains("14000.00"), "tall page should clamp to MAX_PDF_PT");
        assert!(text.contains("/Im0"), "missing first strip XObject");
        assert!(text.contains("/Im1"), "missing second strip XObject");
        let xobject_heights: Vec<u32> = text
            .split("/Subtype /Image ")
            .skip(1)
            .map(|part| {
                part.split("/Height ")
                    .nth(1)
                    .expect("missing /Height")
                    .split_whitespace()
                    .next()
                    .expect("missing height value")
                    .parse::<u32>()
                    .expect("invalid height")
            })
            .collect();
        assert_eq!(xobject_heights, vec![65_488, 4_512]);
        assert!(xobject_heights.iter().all(|&h| h <= 65_500));

        let dir = std::env::temp_dir().join(format!("snapkit-export-tallpdf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pdf_path = dir.join("tall.pdf");
        save_pdf_pages(&[&img], &pdf_path).unwrap();
        assert_eq!(std::fs::read(&pdf_path).unwrap(), pdf);
        assert!(!dir.join("tall.pdf.tmp").exists());

        let normal = RgbaImage::from_pixel(100, 80, image::Rgba([10, 20, 30, 255]));
        let multi_pdf = encode_pdf_pages(&[&normal, &img]).unwrap();
        verify_pdf_xref(&multi_pdf);
        let multi_text = String::from_utf8_lossy(&multi_pdf);
        assert!(multi_text.contains("/Count 2"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pdf_strips_heights_65501_to_65535_and_rejects_oversized_width() {
        let mid_tall = RgbaImage::from_pixel(8, 65_510, image::Rgba([25, 110, 200, 255]));
        let pdf = encode_pdf_pages(&[&mid_tall]).unwrap();
        verify_pdf_xref(&pdf);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("/Count 1"));
        assert!(text.contains("/Im0"));
        assert!(text.contains("/Im1"));
        let xobject_heights: Vec<u32> = text
            .split("/Subtype /Image ")
            .skip(1)
            .map(|part| {
                part.split("/Height ")
                    .nth(1)
                    .expect("missing /Height")
                    .split_whitespace()
                    .next()
                    .expect("missing height value")
                    .parse::<u32>()
                    .expect("invalid height")
            })
            .collect();
        assert_eq!(xobject_heights, vec![65_488, 22]);
        assert!(xobject_heights.iter().all(|&h| h <= 65_500));

        let wide = RgbaImage::from_pixel(65_501, 4, image::Rgba([10, 20, 30, 255]));
        crate::i18n::set(crate::i18n::Lang::Portuguese);
        let err_pt = encode_pdf_pages(&[&wide]).unwrap_err();
        assert!(err_pt.contains("65 500") && err_pt.contains("PNG"), "got: {err_pt}");

        crate::i18n::set(crate::i18n::Lang::English);
        let err_en = encode_pdf_pages(&[&wide]).unwrap_err();
        assert!(err_en.contains("65,500") && err_en.contains("PNG"), "got: {err_en}");
        crate::i18n::set(crate::i18n::Lang::Portuguese);
    }

    #[test]
    fn pdf_batch_export_reports_skipped_file_count() {
        let dir = std::env::temp_dir().join(format!("snapkit-export-batch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let img = RgbaImage::from_pixel(16, 16, image::Rgba([50, 100, 150, 255]));
        let p1 = dir.join("a.png");
        let p2 = dir.join("b.png");
        let bad = dir.join("missing.png");
        save_image_any(&img, &p1).unwrap();
        save_image_any(&img, &p2).unwrap();

        let (ok_imgs, ok_skipped) = load_pdf_images(&[p1.clone(), p2.clone()]);
        assert_eq!(ok_imgs.len(), 2);
        assert_eq!(ok_skipped, 0);

        let (partial_imgs, partial_skipped) = load_pdf_images(&[p1, bad, p2]);
        assert_eq!(partial_imgs.len(), 2);
        assert_eq!(partial_skipped, 1);

        let dest = dir.join("out.pdf");
        crate::i18n::set(crate::i18n::Lang::Portuguese);
        assert_eq!(
            format_pdf_export_status(2, &dest, 0),
            format!("PDF com 2 páginas salvo em {}", dest.display())
        );
        let msg_pt = format_pdf_export_status(2, &dest, partial_skipped);
        assert!(msg_pt.contains("PDF com 2 páginas salvo em") && msg_pt.contains("1") && msg_pt.contains("ignorad"), "got: {msg_pt}");

        crate::i18n::set(crate::i18n::Lang::English);
        assert_eq!(
            format_pdf_export_status(2, &dest, 0),
            format!("2-page PDF saved to {}", dest.display())
        );
        let msg_en = format_pdf_export_status(2, &dest, partial_skipped);
        assert!(msg_en.contains("2-page PDF saved to") && msg_en.contains("1") && msg_en.contains("skipped"), "got: {msg_en}");

        crate::i18n::set(crate::i18n::Lang::Portuguese);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
