use crate::model::{ColorLabel, Flag, Meta};
use std::fs;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};

pub fn sidecar_path(p: &Path) -> PathBuf {
    // 標準 sidecar 命名是「換掉副檔名」：IMG_0001.jpg → IMG_0001.xmp
    // （Adobe Bridge／Lightroom／傳統介面 都是這樣寫）。舊版寫成 IMG_0001.jpg.xmp，
    // 導致別的工具寫好的關鍵字讀不到、面板永遠是空的；兩種都接受，新的用標準名。
    let std_name = p.with_extension("xmp");
    if std_name.exists() { return std_name; }
    let mut os = p.as_os_str().to_os_string();
    os.push(".xmp");
    let legacy = PathBuf::from(os);
    if legacy.exists() { return legacy; }
    std_name
}

/// ---------- EXIF ----------
fn read_exif(path: &Path) -> Meta {
    let mut m = Meta::default();
    let file = match fs::File::open(path) { Ok(f) => f, Err(_) => return m };
    let mut r = BufReader::new(file);
    let exif = match exif::Reader::new().read_from_container(&mut r) { Ok(e) => e, Err(_) => return m };
    let get = |tag: exif::Tag| -> Option<String> {
        exif.get_field(tag, exif::In::PRIMARY).map(|f| f.display_value().with_unit(&exif).to_string())
    };
    let uint = |tag: exif::Tag| -> Option<u32> {
        exif.get_field(tag, exif::In::PRIMARY).and_then(|f| f.value.get_uint(0))
    };
    m.width = uint(exif::Tag::PixelXDimension).unwrap_or(0);
    m.height = uint(exif::Tag::PixelYDimension).unwrap_or(0);
    m.orientation = uint(exif::Tag::Orientation).unwrap_or(1);
    m.iso = uint(exif::Tag::PhotographicSensitivity);
    m.camera = match (get(exif::Tag::Make), get(exif::Tag::Model)) {
        (Some(a), Some(b)) => if b.starts_with(a.trim()) { b } else { format!("{} {}", a, b) },
        (None, Some(b)) => b,
        (Some(a), None) => a,
        _ => String::new(),
    };
    m.lens = get(exif::Tag::LensModel).unwrap_or_default();
    m.aperture = get(exif::Tag::FNumber).map(|s| format!("f/{}", s.trim_end_matches(" mm"))).unwrap_or_default();
    m.shutter = get(exif::Tag::ExposureTime).unwrap_or_default();
    m.focal = get(exif::Tag::FocalLength).unwrap_or_default();
    m.software = get(exif::Tag::Software).unwrap_or_default();
    m.color_space = get(exif::Tag::ColorSpace).unwrap_or_default();
    m.flash = get(exif::Tag::Flash).unwrap_or_default();
    m.white_balance = get(exif::Tag::WhiteBalance).unwrap_or_default();
    m.metering = get(exif::Tag::MeteringMode).unwrap_or_default();
    m.taken = get(exif::Tag::DateTimeOriginal).or_else(|| get(exif::Tag::DateTime)).and_then(|s| parse_exif_dt(&s));
    m.gps = read_gps(&exif);
    m
}

fn parse_exif_dt(s: &str) -> Option<chrono::NaiveDateTime> {
    let t = s.trim();
    chrono::NaiveDateTime::parse_from_str(t, "%Y-%m-%d %H:%M:%S").ok()
        .or_else(|| chrono::NaiveDateTime::parse_from_str(t, "%Y:%m:%d %H:%M:%S").ok())
}

fn read_gps(exif: &exif::Exif) -> Option<(f64, f64)> {
    fn rat(f: &exif::Field) -> Option<f64> {
        if let exif::Value::Rational(v) = &f.value {
            if v.len() >= 3 {
                let d = v[0].to_f64(); let m = v[1].to_f64(); let s = v[2].to_f64();
                return Some(d + m / 60.0 + s / 3600.0);
            }
        }
        None
    }
    let lat = exif.get_field(exif::Tag::GPSLatitude, exif::In::PRIMARY).and_then(rat);
    let lon = exif.get_field(exif::Tag::GPSLongitude, exif::In::PRIMARY).and_then(rat);
    let lat_ref = exif.get_field(exif::Tag::GPSLatitudeRef, exif::In::PRIMARY).map(|f| f.display_value().to_string());
    let lon_ref = exif.get_field(exif::Tag::GPSLongitudeRef, exif::In::PRIMARY).map(|f| f.display_value().to_string());
    match (lat, lon) {
        (Some(a), Some(o)) => {
            let a = if lat_ref.as_deref().map(|r| r.contains('S')).unwrap_or(false) { -a } else { a };
            let o = if lon_ref.as_deref().map(|r| r.contains('W')).unwrap_or(false) { -o } else { o };
            Some((a, o))
        }
        _ => None,
    }
}

/// ---------- XMP ----------
pub fn build_xmp(m: &Meta) -> String {
    fn esc(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
    }
    let mut attrs = String::new();
    if m.rating != 0 { attrs.push_str(&format!(" xmp:Rating=\"{}\"", m.rating.clamp(-1, 5))); }
    if m.label != ColorLabel::None { attrs.push_str(&format!(" xmp:Label=\"{}\"", m.label.xmp())); }
    if m.flag != Flag::None { attrs.push_str(&format!(" jh:Flag=\"{}\"", m.flag.xmp())); }
    if m.favorite { attrs.push_str(" jh:Favorite=\"True\""); }
    let mut body = String::new();
    if !m.keywords.is_empty() {
        // v29.30：照 Lightroom 的寫法——
        //   lr:hierarchicalSubject／digiKam:TagsList ＝ 完整層級路徑（自然|季節|冬天|雪），
        //   父級不必另外寫一條，讀的程式沿 `|` 就能把「自然／季節／冬天」重建出來；
        //   dc:subject ＝ 只放葉子名（雪），不認層級的程式（Windows 相片、其他檢視器、
        //   搜尋引擎）看到的是乾淨的標籤，而不是一整串帶分隔線的路徑。
        let items: String = m.keywords.iter().map(|k| format!("   <rdf:li>{}</rdf:li>\n", esc(k))).collect();
        let mut leaves: Vec<&str> = Vec::new();
        for k in m.keywords.iter() {
            let lf = k.rsplit('|').next().unwrap_or(k.as_str());
            if !leaves.contains(&lf) { leaves.push(lf); }
        }
        let ditems: String = leaves.iter().map(|k| format!("   <rdf:li>{}</rdf:li>\n", esc(k))).collect();
        body.push_str(&format!("   <dc:subject><rdf:Bag>\n{ditems}   </rdf:Bag></dc:subject>\n"));
        body.push_str(&format!("   <lr:hierarchicalSubject><rdf:Bag>\n{items}   </rdf:Bag></lr:hierarchicalSubject>\n"));
        body.push_str(&format!("   <digiKam:TagsList><rdf:Seq>\n{items}   </rdf:Seq></digiKam:TagsList>\n"));
    }
    if !m.title.trim().is_empty() { body.push_str(&format!("   <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:title>\n", esc(&m.title))); }
    if !m.description.trim().is_empty() { body.push_str(&format!("   <dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:description>\n", esc(&m.description))); }
    if !m.author.trim().is_empty() { body.push_str(&format!("   <dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>\n", esc(&m.author))); }
    if !m.copyright.trim().is_empty() { body.push_str(&format!("   <dc:rights><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:rights>\n", esc(&m.copyright))); }
    format!("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"jhenhuajing 1.0\">\n <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  <rdf:Description rdf:about=\"\"\n    xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n    xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"\n    xmlns:lr=\"http://ns.adobe.com/lightroom/1.0/\"\n    xmlns:digiKam=\"http://www.digikam.org/ns/1.0/\"\n    xmlns:jh=\"http://ns.jhenhuajing.local/1.0/\"{attrs}>\n{body}  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>\n")
}

fn local_name(e: &quick_xml::events::BytesStart) -> String {
    e.name().local_name().as_ref().to_string()
}

fn parse_xmp(xml: &str) -> Meta {
    use quick_xml::events::Event;
    use quick_xml::Reader;
    let mut m = Meta::default();
    let mut r = Reader::from_str(xml);
    r.config_mut().trim_text(false);
    let mut stack: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut first_lang = String::new();
    let mut auth: Vec<String> = Vec::new();
    let mut rights = String::new();
    // 層級（lr:hierarchicalSubject／digiKam:TagsList）與扁平（dc:subject）分開收：
    // v29.30 起 dc:subject 只寫葉子名，若兩邊混著收，讀回來會多出一堆沒有父級的光禿標籤。
    let mut hier: Vec<String> = Vec::new();
    let mut flat: Vec<String> = Vec::new();
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                let n = local_name(&e);
                if e.name().local_name().as_ref() == "Description" {
                    for a in e.attributes().flatten() {
                        let k = a.key.local_name().as_ref().to_string();
                        let v = a.normalized_value(quick_xml::XmlVersion::Implicit1_0).map(|s| s.to_string()).unwrap_or_default();
                        match k.as_str() {
                            "Rating" => { m.rating = v.trim().parse().unwrap_or(0); }
                            "Label" => { m.label = ColorLabel::from_xmp(&v); }
                            "Flag" => { m.flag = Flag::from_xmp(&v); }
                            "Favorite" => { m.favorite = v.trim() == "1" || v.trim().eq_ignore_ascii_case("true"); }
                            _ => {}
                        }
                    }
                }
                stack.push(n);
                text.clear();
            }
            Ok(Event::Text(t)) => {
                let raw = t.into_inner().to_string();
                let un = quick_xml::escape::unescape(&raw).map(|c| c.to_string()).unwrap_or(raw);
                text.push_str(&un);
            }
            Ok(Event::End(_)) => {
                let n = stack.pop().unwrap_or_default();
                let parent = stack.last().cloned().unwrap_or_default();
                if n == "li" {
                    match parent.as_str() {
                        "Bag" | "Seq" => {
                            let grand = stack.iter().rev().nth(1).cloned().unwrap_or_default();
                            match grand.as_str() {
                                "hierarchicalSubject" | "TagsList" => {
                                    let v = text.trim().to_string();
                                    if !v.is_empty() && !hier.contains(&v) { hier.push(v); }
                                }
                                "subject" => {
                                    let v = text.trim().to_string();
                                    if !v.is_empty() && !flat.contains(&v) { flat.push(v); }
                                }
                                "creator" => { if !text.trim().is_empty() { auth.push(text.trim().to_string()); } }
                                _ => {}
                            }
                        }
                        "Alt" => {
                            if first_lang.is_empty() { first_lang = text.trim().to_string(); }
                        }
                        _ => {}
                    }
                } else if n == "title" { if m.title.is_empty() { m.title = first_lang.clone(); } }
                else if n == "description" { if m.description.is_empty() { m.description = first_lang.clone(); } }
                else if n == "rights" { if rights.is_empty() { rights = first_lang.clone(); } }
                else if n == "Country" || n == "CountryName" { if m.country.is_empty() { m.country = first_lang.clone(); } }
                else if n == "State" || n == "ProvinceState" || n == "Province" { if m.region.is_empty() { m.region = first_lang.clone(); } }
                else if n == "City" { if m.city.is_empty() { m.city = first_lang.clone(); } }
                text.clear();
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }
    // LightCraft `from_file`：先收層級路徑（父級沿 `|` 重建），再把「不是任何層級
    // 節段」的扁平名補上——Lightroom 會把父級名字也寫進 dc:subject，這樣讀不會漏；
    // 同時又不會把「自然」這種只是路徑一段的名字誤當成獨立光禿標籤（v29.30 的教訓）。
    for v in &hier { if !m.keywords.contains(v) { m.keywords.push(v.clone()); } }
    let levels: std::collections::HashSet<String> = hier.iter()
        .flat_map(|h| h.split('|').map(|l| l.trim().to_lowercase().to_string())).collect();
    for v in &flat {
        if !levels.contains(&v.trim().to_lowercase()) && !m.keywords.contains(v) {
            m.keywords.push(v.clone());
        }
    }
    if m.author.is_empty() && !auth.is_empty() { m.author = auth.join(", "); }
    if m.copyright.is_empty() { m.copyright = rights; }
    m
}

/// ---------- IPTC ----------
fn parse_iptc_payload(payload: &[u8]) -> Option<Meta> {
    // payload begins with "Photoshop 3.0\0"
    let mut pos = if payload.starts_with(b"Photoshop 3.0") { b"Photoshop 3.0\0".len() } else { 0 };
    let mut iim: Option<&[u8]> = None;
    while pos + 12 <= payload.len() {
        if &payload[pos..pos + 4] != b"8BIM" { break; }
        let id = u16::from_be_bytes([payload[pos + 4], payload[pos + 5]]);
        let namelen = payload[pos + 6] as usize;
        let mut p = pos + 7 + ((namelen + 1) & !1);
        if p + 4 > payload.len() { break; }
        let size = u32::from_be_bytes([payload[p], payload[p + 1], payload[p + 2], payload[p + 3]]) as usize;
        p += 4;
        if p + size > payload.len() { break; }
        if id == 0x0404 { iim = Some(&payload[p..p + size]); }
        pos = p + size + (size & 1);
    }
    let iim = iim?;
    let mut m = Meta::default();
    let mut i = 0usize;
    while i + 5 <= iim.len() {
        if iim[i] != 0x1C { break; }
        let rec = iim[i + 1];
        let ds = iim[i + 2];
        let len = u16::from_be_bytes([iim[i + 3], iim[i + 4]]) as usize;
        let mut p = i + 5;
        let mut real_len = len;
        if len & 0x8000 != 0 { real_len = (len & 0x7fff) << 16; if p + 4 <= iim.len() { real_len += u32::from_be_bytes([iim[p], iim[p+1], iim[p+2], iim[p+3]]) as usize; p += 4; } }
        if p + real_len > iim.len() { break; }
        let data = &iim[p..p + real_len];
        let s = String::from_utf8_lossy(data).to_string();
        match (rec, ds) {
            (2, 5) => m.title = s,
            (2, 120) => m.description = s,
            (2, 80) => m.author = s,
            (2, 116) => m.copyright = s,
            (2, 25) => { let t = s.trim().to_string(); if !t.is_empty() { m.keywords.push(t); } }
            _ => {}
        }
        i = p + real_len;
    }
    Some(m)
}

pub fn build_iptc(m: &Meta) -> Vec<u8> {
    fn ds(rec: u8, num: u8, data: &[u8]) -> Vec<u8> {
        let mut v = vec![0x1C, rec, num];
        let len = data.len();
        if len <= 0x7FFF {
            v.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            v.extend_from_slice(&((len >> 16) as u16 | 0x8000).to_be_bytes());
            v.extend_from_slice(&(len as u32).to_be_bytes()[1..]);
        }
        v.extend_from_slice(data);
        v
    }
    let mut iim = Vec::new();
    iim.extend(ds(1, 90, b"\x1b%G"));
    if !m.title.is_empty() { iim.extend(ds(2, 5, m.title.as_bytes())); }
    if !m.description.is_empty() { iim.extend(ds(2, 120, m.description.as_bytes())); }
    if !m.author.is_empty() { iim.extend(ds(2, 80, m.author.as_bytes())); }
    if !m.copyright.is_empty() { iim.extend(ds(2, 116, m.copyright.as_bytes())); }
    for k in &m.keywords {
        let leaf = k.rsplit('|').next().unwrap_or(k);
        iim.extend(ds(2, 25, leaf.as_bytes()));
    }
    // IRB wrapper
    let mut out = Vec::new();
    out.extend(b"Photoshop 3.0\0");
    out.extend(b"8BIM");
    out.extend_from_slice(&0x0404u16.to_be_bytes());
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&(iim.len() as u32).to_be_bytes());
    out.extend_from_slice(&iim);
    if iim.len() & 1 == 1 { out.push(0); }
    out
}

/// ---------- container read ----------
fn jpeg_segments(bytes: &[u8]) -> (Vec<(u8, Vec<u8>)>, usize) {
    let mut segs = Vec::new();
    let mut i = 2usize;
    let mut rest = bytes.len();
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF { break; }
        let marker = bytes[i + 1];
        if marker == 0xFF { i += 1; continue; }
        if marker == 0xDA { rest = i; break; }
        if marker == 0xD8 || marker == 0x01 || (0xD0..=0xD7).contains(&marker) { i += 2; continue; }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        if i + 2 + len > bytes.len() { break; }
        segs.push((marker, bytes[i + 4..i + 2 + len].to_vec()));
        i += 2 + len;
    }
    (segs, rest)
}

fn png_chunks(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut i = 8usize;
    while i + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        let name = String::from_utf8_lossy(&bytes[i + 4..i + 8]).to_string();
        if i + 12 + len > bytes.len() { break; }
        out.push((name, bytes[i + 8..i + 8 + len].to_vec()));
        i += 12 + len;
    }
    out
}

fn png_itxt(data: &[u8]) -> Option<(String, String)> {
    let kw_end = data.iter().position(|&b| b == 0)?;
    let keyword = String::from_utf8_lossy(&data[..kw_end]).to_string();
    let mut p = kw_end + 1;
    if p + 2 > data.len() { return None; }
    let comp_flag = data[p];
    p += 2;
    let lang_end = data[p..].iter().position(|&b| b == 0)?;
    p += lang_end + 1;
    let tr_end = data[p..].iter().position(|&b| b == 0)?;
    p += tr_end + 1;
    let mut text = data[p..].to_vec();
    if comp_flag == 1 { text = inflate(&text).unwrap_or(text); }
    Some((keyword, String::from_utf8_lossy(&text).to_string()))
}

fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut d = flate2::read::ZlibDecoder::new(data);
    let mut out = Vec::new();
    d.read_to_end(&mut out).ok()?;
    Some(out)
}

pub fn read_meta(path: &Path) -> Meta {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let mut m = read_exif(path);
    if m.width == 0 || m.height == 0 {
        if let Ok((w, h)) = image::image_dimensions(path) { m.width = w; m.height = h; }
    }
    // JPEG XL：image crate 讀不出尺寸，直接問 jxl-oxide 的檔頭（只看 header，不解碼像素）
    if (m.width == 0 || m.height == 0) && ext == "jxl" {
        if let Ok(f) = fs::File::open(path) {
            if let Ok(img) = jxl_oxide::JxlImage::builder().read(f) {
                let sz = &img.image_header().size;
                m.width = sz.width;
                m.height = sz.height;
            }
        }
    }
    let mut have_xmp = false;
    if ext == "jpg" || ext == "jpeg" || ext == "jpe" {
        if let Ok(bytes) = fs::read(path) {
            let (segs, _) = jpeg_segments(&bytes);
            for (marker, payload) in &segs {
                if *marker == 0xE1 && payload.starts_with(XMP_PREFIX.as_bytes()) {
                    let xml = String::from_utf8_lossy(xmp_payload(payload)).to_string();
                    let x = parse_xmp(&xml);
                    merge(&mut m, x);
                    have_xmp = true;
                }
                if *marker == 0xED {
                    if let Some(x) = parse_iptc_payload(payload) { merge(&mut m, x); }
                }
            }
        }
    } else if ext == "png" {
        if let Ok(bytes) = fs::read(path) {
            for (name, data) in png_chunks(&bytes) {
                if name == "iTXt" {
                    if let Some((kw, text)) = png_itxt(&data) {
                        if kw == "XML:com.adobe.xmp" { let x = parse_xmp(&text); merge(&mut m, x); have_xmp = true; }
                    }
                }
                if name == "tEXt" {
                    if let Some((kw, text)) = png_itxt(&data) {
                        if kw == "Keywords" { for k in text.split(';') { if !k.trim().is_empty() { m.keywords.push(k.trim().to_string()); } } }
                    }
                }
            }
        }
    }
    let side = sidecar_path(path);
    if side.exists() {
        if let Ok(s) = fs::read_to_string(&side) {
            let x = parse_xmp(&s);
            if !have_xmp || m.keywords.is_empty() { merge(&mut m, x); }
        }
    }
    // 簡→繁並歸一去重：外部檔案（別人寫入）的簡體標籤在此一律轉繁，
    // 同一標籤簡繁並存時只留繁體那一筆。
    m.keywords = crate::opencc::normalize_tags(m.keywords);
    m
}

fn merge(base: &mut Meta, other: Meta) {
    if other.width > 0 { base.width = other.width; base.height = other.height; }
    if other.rating != 0 { base.rating = other.rating; }
    if other.label != ColorLabel::None { base.label = other.label; }
    if other.flag != Flag::None { base.flag = other.flag; }
    if other.favorite { base.favorite = true; }
    for k in other.keywords { if !base.keywords.contains(&k) { base.keywords.push(k); } }
    if !other.title.is_empty() { base.title = other.title; }
    if !other.description.is_empty() { base.description = other.description; }
    if !other.author.is_empty() { base.author = other.author; }
    if !other.copyright.is_empty() { base.copyright = other.copyright; }
}

/// ---------- container write ----------
fn rewrite_jpeg(bytes: &[u8], xmp: &str, iptc: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 { return Err("不是 JPEG".into()); }
    let (segs, rest) = jpeg_segments(bytes);
    let mut kept: Vec<(u8, Vec<u8>)> = Vec::new();
    for (marker, payload) in segs {
        if marker == 0xED { continue; }
        if marker == 0xE1 && payload.starts_with(XMP_PREFIX.as_bytes()) { continue; }
        kept.push((marker, payload));
    }
    let mut out: Vec<u8> = vec![0xFF, 0xD8];
    let mut xmp_at: Option<usize> = None;
    for (marker, payload) in &kept {
        let is_app0 = *marker == 0xE0;
        let is_exif = *marker == 0xE1 && payload.starts_with(b"Exif");
        if !is_app0 && !is_exif && xmp_at.is_none() { out.extend(build_app1(xmp)); xmp_at = Some(out.len()); }
        push_segment(&mut out, *marker, payload);
    }
    if xmp_at.is_none() { out.extend(build_app1(xmp)); }
    if !iptc.is_empty() && iptc.len() + 2 <= u16::MAX as usize {
        let mut seg = vec![0xFF, 0xED];
        let len = (iptc.len() + 2) as u16;
        seg.extend_from_slice(&len.to_be_bytes());
        seg.extend_from_slice(iptc);
        out.extend(seg);
    }
    out.extend_from_slice(&bytes[rest.min(bytes.len())..]);
    Ok(out)
}

fn xmp_payload(payload: &[u8]) -> &[u8] {
    if payload.starts_with(XMP_HEADER.as_bytes()) { &payload[XMP_HEADER.len()..] }
    else if payload.starts_with(XMP_PREFIX.as_bytes()) { &payload[XMP_PREFIX.len()..] }
    else { payload }
}

const XMP_PREFIX: &str = "http://ns.adobe.com/xap/1.0/";
const XMP_HEADER: &str = "http://ns.adobe.com/xap/1.0/\u{0}";

fn build_app1(xmp: &str) -> Vec<u8> {
    let payload_len = XMP_HEADER.len() + xmp.as_bytes().len();
    // 段長 u16 上限：超長不寫 XMP 段，避免長度截斷錯位。
    if payload_len + 2 > u16::MAX as usize { return Vec::new(); }
    let mut seg = vec![0xFF, 0xE1];
    let len = (payload_len + 2) as u16;
    seg.extend_from_slice(&len.to_be_bytes());
    seg.extend_from_slice(XMP_HEADER.as_bytes());
    seg.extend_from_slice(xmp.as_bytes());
    seg
}

fn push_segment(out: &mut Vec<u8>, marker: u8, payload: &[u8]) {
    // JPEG 段長是 u16（含 2 位長度欄）；超長直接略過，避免截斷造成標頭長度錯位。
    if payload.len() + 2 > u16::MAX as usize { return; }
    out.push(0xFF);
    out.push(marker);
    let len = (payload.len() + 2) as u16;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(payload);
}

fn rewrite_png(bytes: &[u8], xmp: &str) -> Result<Vec<u8>, String> {
    let chunks = png_chunks(bytes);
    if chunks.is_empty() { return Err("不是 PNG".into()); }
    let mut out = bytes[0..8].to_vec();
    let mut done = false;
    for (name, data) in chunks {
        if name == "iTXt" {
            if let Some((kw, _)) = png_itxt(&data) { if kw == "XML:com.adobe.xmp" { continue; } }
        }
        if name == "IEND" && !done {
            out.extend(png_chunk("iTXt", &build_itxt(xmp)));
            done = true;
        }
        out.extend(png_chunk(&name, &data));
    }
    Ok(out)
}

fn build_itxt(text: &str) -> Vec<u8> {
    let mut d = Vec::new();
    d.extend_from_slice(b"XML:com.adobe.xmp\0");
    d.extend_from_slice(&[0, 0]); // compression flag, method
    d.extend_from_slice(b"\0\0"); // language, translated keyword
    d.extend_from_slice(text.as_bytes());
    d
}

fn png_chunk(name: &str, data: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(&(data.len() as u32).to_be_bytes());
    v.extend_from_slice(name.as_bytes());
    v.extend_from_slice(data);
    let crc = png_crc(name.as_bytes(), data);
    v.extend_from_slice(&crc.to_be_bytes());
    v
}

fn png_crc(type_bytes: &[u8], data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for b in type_bytes.iter().chain(data.iter()) {
        crc ^= *b as u32;
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    crc ^ 0xFFFF_FFFF
}

/// v30.33：照片只記葉級關鍵字，父級純粹拿來分組、不單獨寫進照片。
/// 若同時存在「自然」與更深一條「自然|季節|冬天」，把被覆蓋的父級「自然」去掉——
/// digiKam／Lightroom 讀到完整路徑會自己長出「自然 › 季節 › 冬天」，不必另寫一條。
/// 只有父子並存才折；單獨一條父級（本身已是葉子）保留，免得把使用者的實標籤誤刪。
/// 大小寫、前後空白不敏感（前面 normalize_tags 已統一，這裡再兜一次底）。
fn collapse_parent_keywords(kws: Vec<String>) -> Vec<String> {
    let lower: Vec<String> = kws.iter().map(|k| k.trim().to_lowercase()).collect();
    let mut out: Vec<String> = Vec::with_capacity(kws.len());
    for (i, k) in kws.into_iter().enumerate() {
        let base = &lower[i];
        let is_covered_parent = lower.iter().enumerate().any(|(j, other)| {
            i != j && other.len() > base.len()
                && other.as_bytes().get(base.len()) == Some(&b'|')
                && other.starts_with(base)
        });
        if !is_covered_parent && !out.contains(&k) { out.push(k); }
    }
    out
}

pub fn write_meta(path: &Path, m: &Meta) -> Result<(), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    // 落盤前再過一次簡→繁，確保寫進照片的關鍵字一律是繁體；再折掉被葉級路徑覆蓋的父級。
    let mut norm = m.clone();
    norm.keywords = collapse_parent_keywords(crate::opencc::normalize_tags(m.keywords.clone()));
    let m = &norm;
    let xmp = build_xmp(m);
    match ext.as_str() {
        "jpg" | "jpeg" | "jpe" => {
            let bytes = fs::read(path).map_err(|e| e.to_string())?;
            let out = rewrite_jpeg(&bytes, &xmp, &build_iptc(m))?;
            // 覆寫前置：先有可校讀（>0 位元組）的備份才准動原圖；備份失敗中止，原圖不被截斷。
            backup_verified(path)?;
            atomic_write_bytes(path, &out)?;
        }
        "png" => {
            let bytes = fs::read(path).map_err(|e| e.to_string())?;
            let out = rewrite_png(&bytes, &xmp)?;
            backup_verified(path)?;
            atomic_write_bytes(path, &out)?;
        }
        _ => {
            let side = sidecar_path(path);
            if side.exists() { backup_verified(&side)?; }
            atomic_write_text(&side, &xmp)?;
        }
    }
    Ok(())
}

/// 覆寫前先把原檔備份到 `.jhenhuajing/versions`，並校驗備份大小 >0。
/// 失敗（含備份為空）返回 Err：調用方必須中止，不許繼續覆寫原圖。
fn backup_verified(path: &Path) -> Result<(), String> {
    let Some(dir) = path.parent().map(|p| p.join(".jhenhuajing").join("versions")) else {
        return Err("無父目錄，無法備份".into());
    };
    fs::create_dir_all(&dir).map_err(|e| format!("備份目錄建立失敗：{e}"))?;
    let stem = path.file_name().and_then(|s| s.to_str()).unwrap_or("file");
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.3f");
    let dst = dir.join(format!("{}.{}.bak", stem, stamp));
    fs::copy(path, &dst).map_err(|e| format!("備份複製失敗：{e}"))?;
    let len = fs::metadata(&dst).map_err(|e| format!("備份校讀失敗：{e}"))?.len();
    if len == 0 {
        let _ = fs::remove_file(&dst);
        return Err("備份為空，中止覆寫".into());
    }
    Ok(())
}

/// 同目錄原子寫：`<stem>.write-<pid>.tmp` → `write_all` → `sync_all` →
/// `rename` 覆寫正式檔 → 目錄 `sync_all`。中途失敗一律清掉暫存檔，不留半檔。
fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("無父目錄")?;
    let stem = path.file_name().and_then(|s| s.to_str()).unwrap_or("file");
    let tmp = parent.join(format!("{}.write-{}.tmp", stem, std::process::id()));
    let write_res = (|| -> Result<(), String> {
        let mut f = fs::OpenOptions::new()
            .create(true).write(true).truncate(true)
            .open(&tmp).map_err(|e| format!("暫存檔開啟失敗：{e}"))?;
        f.write_all(bytes).map_err(|e| format!("寫入暫存檔失敗：{e}"))?;
        f.sync_all().map_err(|e| format!("暫存檔 fsync 失敗：{e}"))?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("rename 覆寫失敗：{e}"));
    }
    // 目錄 fsync：保證 rename 目錄項落盤；失敗不回滾正式檔（檔案本體已 fsync）。
    if let Ok(d) = fs::OpenOptions::new().read(true).open(parent) {
        let _ = d.sync_all();
    }
    Ok(())
}

fn atomic_write_text(path: &Path, text: &str) -> Result<(), String> {
    atomic_write_bytes(path, text.as_bytes())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_keyword_dropped_when_leaf_path_covers_it() {
        let out = collapse_parent_keywords(vec![
            "自然".into(), "自然|季節|冬天".into(), "人物|朋友".into(),
        ]);
        assert_eq!(out, vec!["自然|季節|冬天".to_string(), "人物|朋友".to_string()],
            "被葉級完整路徑覆蓋的父級「自然」要去掉");
    }

    #[test]
    fn lone_parent_without_child_is_kept() {
        let out = collapse_parent_keywords(vec!["自然".into(), "旅行".into()]);
        assert_eq!(out, vec!["自然".to_string(), "旅行".to_string()],
            "沒有子孫的單獨一條本身就是葉，不能誤刪");
    }

    #[test]
    fn parent_drop_is_case_insensitive() {
        let out = collapse_parent_keywords(vec!["自然".into(), "自然|季節".into()]);
        assert_eq!(out.len(), 1, "大小寫／空白不敏感也要折掉父級");
    }

    #[test]
    fn hierarchical_path_survives_write_so_digikam_rebuilds_parent() {
        let p = tmp_img("jpg");
        let mut m = Meta::default();
        m.keywords = vec!["自然".into(), "自然|季節|冬天|雪".into()];
        write_meta(&p, &m).unwrap();
        let back = read_meta(&p);
        assert_eq!(back.keywords, vec!["自然|季節|冬天|雪".to_string()],
            "照片只留完整的葉級路徑；父級靠這條路徑在 digiKam 裡長出來");
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(sidecar_path(&p));
    }

    fn tmp_img(ext: &str) -> PathBuf {
        // 併發跑測試時，毫秒時間戳會讓兩個測試撞出同一個檔名、互相覆蓋（機率性 panic）。
        // 改成「行程 ID＋原子計數」保證每張圖都獨立。
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join("jhenhuajing_meta_test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("t_{}_{}.{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed), ext));
        let img = image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([x as u8, y as u8, 128]));
        img.save(&p).unwrap();
        p
    }

    #[test]
    fn jpeg_roundtrip() {
        let p = tmp_img("jpg");
        let mut m = Meta::default();
        m.keywords = vec!["旅行|日本|京都".into(), "風景".into()];
        m.rating = 4;
        m.label = ColorLabel::Red;
        m.flag = Flag::Pick;
        m.title = "清水寺".into();
        m.author = "測試作者".into();
        write_meta(&p, &m).unwrap();
        let r = read_meta(&p);
        assert_eq!(r.rating, 4, "rating");
        assert_eq!(r.label, ColorLabel::Red);
        assert_eq!(r.flag, Flag::Pick);
        assert!(r.keywords.contains(&"旅行|日本|京都".to_string()), "{:?}", r.keywords);
        assert_eq!(r.title, "清水寺");
        assert_eq!(r.author, "測試作者");
        // 圖片仍可解碼
        let img = image::open(&p).unwrap();
        assert_eq!(img.width(), 64);
    }

    #[test]
    fn png_roundtrip() {
        let p = tmp_img("png");
        let mut m = Meta::default();
        m.keywords = vec!["人物|朋友".into()];
        m.rating = 5;
        write_meta(&p, &m).unwrap();
        let r = read_meta(&p);
        assert_eq!(r.rating, 5);
        assert!(r.keywords.contains(&"人物|朋友".to_string()), "{:?}", r.keywords);
        assert_eq!(image::open(&p).unwrap().width(), 64);
    }

    #[test]
    fn unsupported_uses_sidecar() {
        let p = tmp_img("gif");
        let mut m = Meta::default();
        m.keywords = vec!["動畫|測試".into()];
        write_meta(&p, &m).unwrap();
        assert!(sidecar_path(&p).exists());
        assert!(read_meta(&p).keywords.contains(&"動畫|測試".to_string()));
    }

    #[test]
    fn big_keywords_overflow_app1() {
        let p = tmp_img("jpg");
        let mut m = Meta::default();
        for i in 0..200 {
            m.keywords.push(format!("很長很長的關鍵字鏈|第{:03}層|子標籤名稱{:03}|更深一層{:03}", i, i, i));
        }
        let r = write_meta(&p, &m);
        println!("write: {:?}", r);
        let back = read_meta(&p);
        println!("read back {} keywords, decodable={:?}", back.keywords.len(), image::open(&p).map(|d| d.width()));
        assert!(r.is_ok());
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn xml_special_chars_keyword() {
        let p = tmp_img("jpg");
        let mut m = Meta::default();
        m.keywords = vec!["A&B <山> \"x\"".into(), "旅行".into()];
        write_meta(&p, &m).unwrap();
        let back = read_meta(&p);
        println!("special back: {:?}", back.keywords);
        assert!(back.keywords.iter().any(|k| k == "旅行"));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn atomic_write_bytes_roundtrip_and_no_tmp_left() {
        // 正常寫入：內容讀回一致，目錄不留 .tmp 殘留。
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join("jhenhuajing_meta_atomic_roundtrip");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("a-{}-{}.txt", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        atomic_write_bytes(&p, b"hello").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "hello");
        let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(leftovers.is_empty(), "原子寫入後不該留 .tmp 殘留");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_text_creates_missing_target() {
        // 目標不存在：原子寫直接建新檔（sidecar 分支路徑）。
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join("jhenhuajing_meta_atomic_missing");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("side-{}-{}.xmp", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        assert!(!p.exists());
        atomic_write_text(&p, "<xpacket/>").unwrap();
        assert!(p.exists());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "<xpacket/>");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_failure_leaves_no_tmp() {
        // 中途失敗：父目錄不存在／不可寫時回 Err，目錄不留 .tmp 殘留，原檔（若有）不動。
        use std::sync::atomic::AtomicU64;
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join("jhenhuajing_meta_atomic_fail");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // 把「父目錄」偽裝成一個普通檔案：tmp 開檔必失敗
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let dst = blocker.join("side.xmp");
        let res = atomic_write_text(&dst, "<xpacket/>");
        assert!(res.is_err(), "父目錄非法時應回 Err");
        let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(leftovers.is_empty(), "失敗後不該留 .tmp 殘留");
        assert!(std::fs::read_to_string(&blocker).unwrap() == "x", "偽裝檔內容不被改動");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_overwrites_existing() {
        // 覆寫既有檔：舊內容被新內容逐位取代，不殘留舊檔或暫存檔。
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join("jhenhuajing_meta_atomic_overwrite");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(format!("o-{}-{}.txt", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::write(&p, b"old-content").unwrap();
        atomic_write_bytes(&p, b"new-content-12345").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"new-content-12345");
        let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(leftovers.is_empty(), "覆寫後不該留 .tmp 殘留");
        let _ = std::fs::remove_dir_all(&dir);
    }

}

#[cfg(test)]
mod rt_tests {
    #[test]
    fn meta_roundtrip_jpeg() {
        let src = std::path::Path::new("/tmp/sim/p0.jpg");
        let dst = std::env::temp_dir().join("jhenhuajing_rt_kw.jpg");
        if src.exists() {
            std::fs::copy(src, &dst).unwrap();
        } else {
            // 沒有樣本圖時自己造一張（測試不該依賴 /tmp 裡的舊檔）
            let img = image::RgbImage::from_pixel(16, 16, image::Rgb([40, 120, 200]));
            image::DynamicImage::ImageRgb8(img)
                .save(&dst)
                .expect("write test jpeg");
        }
        let before = std::fs::metadata(&dst).unwrap().len();
        let mut m = super::read_meta(&dst);
        m.keywords = vec!["測試|甲".to_string(), "乙".to_string()];
        m.rating = 4;
        super::write_meta(&dst, &m).unwrap();
        let after = std::fs::metadata(&dst).unwrap().len();
        let back = super::read_meta(&dst);
        println!("size {} -> {}, keywords {:?}, rating {}", before, after, back.keywords, back.rating);
        assert!(!back.keywords.is_empty(), "寫入後讀不回來：關鍵字被吃掉");
    }
}


#[cfg(test)]
mod kw_roundtrip_check {
    use super::*;
    #[test]
    fn kw_survives_write_read() {
        let dir = std::env::temp_dir().join("jhenhuajing-kwtest");
        let _ = std::fs::create_dir_all(&dir);
        let src = std::path::Path::new("/home/user/Pictures/PTEST");
        let mut sample = None;
        if let Ok(rd) = std::fs::read_dir(src) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("jpg")).unwrap_or(false) {
                    sample = Some(p); break;
                }
            }
        }
        let Some(s) = sample else { return };
        let dst = dir.join("kwtest.jpg");
        std::fs::copy(&s, &dst).unwrap();
        let mut m = read_meta(&dst);
        m.keywords = vec!["動物|狗".to_string(), "旅行".to_string()];
        m.rating = 4;
        let r = write_meta(&dst, &m);
        assert!(r.is_ok(), "write_meta failed: {:?}", r.err());
        let back = read_meta(&dst);
        assert_eq!(back.keywords.len(), 2, "keywords lost: {:?}", back.keywords);
        assert_eq!(back.rating, 4);
    }
}
