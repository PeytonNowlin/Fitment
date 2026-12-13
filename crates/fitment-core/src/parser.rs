use crate::model::{AcesDocument, App, AppLocation, Header, NoteRef, ParseWarning, QualifierRef};
use anyhow::{bail, ensure, Context, Result};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::borrow::Cow;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;

pub fn parse_file(path: impl AsRef<Path>) -> Result<AcesDocument> {
    let path = path.as_ref();
    parse_stream(path, |_, _| Ok(()))
}

pub fn parse_bytes(bytes: &[u8]) -> Result<AcesDocument> {
    read(bytes, false, |_, _| Ok(()))
}

/// Inspect only the header for the Enhanced release comparison. This is never a validation.
pub fn read_header(path: &Path) -> Result<Header> {
    Ok(read(BufReader::new(File::open(path)?), true, |_, _| Ok(()))?.header)
}

/// The visitor may drain completed applications. The partially read one lives in the parser.
pub(crate) fn parse_stream(
    path: &Path,
    visit: impl FnMut(&mut AcesDocument, u64) -> Result<()>,
) -> Result<AcesDocument> {
    let file = File::open(path).with_context(|| format!("Cannot open {}", path.display()))?;
    read(BufReader::with_capacity(128 * 1024, file), false, visit)
}

// Track the original byte stream, including indentation, comments, escaped text
// and markup. quick-xml may consume a single '<' as lookahead after a text event.
struct Source<R> {
    input: R,
    line: u32,
    line_start: u64,
    continuation_bytes: u64,
    previous_cr: bool,
    position: u64,
}

impl<R: BufRead> Read for Source<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let size = self.fill_buf()?.read(buf)?;
        self.consume(size);
        Ok(size)
    }
}

impl<R: BufRead> BufRead for Source<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.input.fill_buf()
    }

    fn consume(&mut self, n: usize) {
        if let Ok(bytes) = self.input.fill_buf() {
            for (i, &b) in bytes.iter().take(n).enumerate() {
                if matches!(b, b'\n' | b'\r') {
                    // CRLF is a single line break, even across reader buffers.
                    if b != b'\n' || !self.previous_cr {
                        self.line = self.line.saturating_add(1);
                    }
                    self.line_start = self.position + i as u64 + 1;
                    self.continuation_bytes = 0;
                } else if b & 0xc0 == 0x80 {
                    // Columns count Unicode code points. Byte offsets still
                    // refer to the original file used by the snippet reader.
                    self.continuation_bytes += 1;
                }
                self.previous_cr = b == b'\r';
            }
        }
        self.position += n as u64;
        self.input.consume(n);
    }
}

fn read<R: BufRead>(
    mut input: R,
    header_only: bool,
    mut visit: impl FnMut(&mut AcesDocument, u64) -> Result<()>,
) -> Result<AcesDocument> {
    // quick-xml omits a leading UTF-8 BOM from its event offsets. Account
    // for it once, without treating it as a visible character in column 1.
    let bom = b"\xef\xbb\xbf";
    let start = if input.fill_buf()?.starts_with(bom) {
        input.consume(bom.len());
        ensure!(
            !input.fill_buf()?.starts_with(bom),
            "Repeated UTF-8 byte order mark."
        );
        bom.len() as u64
    } else {
        0
    };
    let mut reader = Reader::from_reader(Source {
        input,
        line: 1,
        line_start: start,
        continuation_bytes: 0,
        previous_cr: false,
        position: start,
    });
    reader.config_mut().expand_empty_elements = true;
    reader.config_mut().check_comments = true;
    let mut doc = AcesDocument::default();
    let mut buf = Vec::new();
    let mut depth = 0usize;
    let mut root = false;
    let mut declared = false;
    let mut section = String::new();
    let mut field = String::new();
    let mut text = String::new();
    let mut app = App::default();
    let mut last_visit = 0;
    let mut seen_header = false;
    let mut seen_footer = false;
    let mut seen_app = false;
    let mut seen_part = false;
    let mut seen_qty = false;
    loop {
        let offset = start + reader.buffer_position();
        let line = reader.get_ref().line;
        let column = offset
            .saturating_sub(reader.get_ref().line_start)
            .saturating_sub(reader.get_ref().continuation_bytes)
            .saturating_add(1)
            .min(u32::MAX as u64) as u32;
        if offset - last_visit >= 256 * 1024 {
            visit(&mut doc, offset)?;
            last_visit = offset;
        }
        buf.clear();
        let event = reader
            .read_event_into(&mut buf)
            .with_context(|| format!("Unable to read XML at line {line}"))?;
        match event {
            Event::Start(e) => {
                let raw = e.name();
                let name = std::str::from_utf8(raw.as_ref()).context("Use a UTF-8 XML export")?;
                ensure!(depth < 128, "XML nesting is too deep at line {line}.");
                ensure!(valid_name(name), "Invalid XML element at line {line}.");
                let attrs = attributes(&e).with_context(|| format!("Invalid XML attributes at line {line}"))?;
                let attr = |key: &str| attrs.iter().find(|(k,_)| *k == key).map(|(_,v)| v.as_ref());
                if depth == 0 {
                    ensure!(!root && name == "ACES", "Choose one ACES XML catalog. Expected a single ACES root element at line {line}.");
                    root = true;
                    doc.aces_version = attr("version").map(str::to_owned);
                } else if depth == 1 {
                    section.clear();
                    section.push_str(name);
                    match name {
                        "Header" => {
                            ensure!(!seen_header && !seen_app && !seen_footer, "Unexpected Header at line {line}.");
                            seen_header = true;
                        }
                        "Footer" => {
                            ensure!(!seen_footer, "Duplicate Footer at line {line}.");
                            seen_footer = true;
                        }
                        "App" => {
                            if header_only { return Ok(doc); }
                            ensure!(!seen_footer, "Application after Footer at line {line}.");
                            seen_app = true;
                            seen_part = false;
                            seen_qty = false;
                            app = App {
                                app_id: attr("id").unwrap_or_default().trim().into(),
                                action: attr("action").map(str::to_owned),
                                location: AppLocation { line, column, byte_offset: offset },
                                ..App::default()
                            };
                            for (key, _) in &attrs {
                                if !matches!(*key, "id" | "action" | "ref") {
                                    push_warning(&mut doc.parse_warnings, line, column, offset,
                                        format!("Unexpected attribute '{key}' on <App>"), Some(app.app_id.clone()));
                                }
                            }
                        }
                        "ACES" => bail!("Nested ACES catalog at line {line}."),
                        _ => push_warning(&mut doc.parse_warnings,line,column,offset,
                            format!("Unexpected top-level element <{name}> under <ACES>"),None),
                    }
                } else {
                    ensure!(!matches!(name, "ACES" | "App" | "Header" | "Footer"), "Unexpected {name} at line {line}.");
                    if depth == 2 {
                        field.clear();
                        field.push_str(name);
                        text.clear();
                        match section.as_str() {
                            "App" => {
                                match name {
                                    "Part" if std::mem::replace(&mut seen_part, true) => app.invalid_fields.push("Part is repeated".into()),
                                    "Qty" | "Quantity" if std::mem::replace(&mut seen_qty, true) => app.invalid_fields.push("Qty is repeated".into()),
                                    _ => {}
                                }
                                begin_app_field(&mut app, name, &attrs, &mut field, &mut doc.parse_warnings);
                            }
                            "Header" if !is_known_header_element(name) => push_warning(&mut doc.parse_warnings,line,column,offset,
                                format!("Unexpected element <{name}> under <Header>"),None),
                            "Footer" if name != "RecordCount" => push_warning(&mut doc.parse_warnings,line,column,offset,
                                format!("Unexpected element <{name}> under <Footer>"),None),
                            _ => {}
                        }
                    }
                }
                depth += 1;
            }
            Event::Text(t) => {
                let value = t.unescape().with_context(||format!("Invalid XML text at line {line}"))?;
                ensure!(!value.chars().any(invalid_xml_char) && !t.as_ref().windows(3).any(|w| w == b"]]>"), "Invalid XML text at line {line}.");
                if depth >= 3 { text.push_str(&value); }
                else { ensure!(value.trim().is_empty(), "Unexpected text outside a field at line {line}."); }
            }
            Event::CData(t) => {
                ensure!(depth >= 3, "Unexpected CDATA at line {line}.");
                let value = std::str::from_utf8(t.as_ref()).context("Use a UTF-8 XML export")?;
                ensure!(!value.chars().any(invalid_xml_char), "Invalid XML text at line {line}.");
                text.push_str(value);
            }
            Event::End(_) => {
                depth = depth.checked_sub(1).context("Unexpected closing tag")?;
                if depth == 2 {
                    let value = text.trim();
                    let nonempty = || (!value.is_empty()).then(|| value.to_owned());
                    match section.as_str() {
                        "Header" => set_header_field(&mut doc.header, &field, nonempty()),
                        "Footer" if field == "RecordCount" => {
                            doc.footer.record_count = value.parse().ok();
                            if doc.footer.record_count.is_none() {
                                push_warning(&mut doc.parse_warnings,line,column,offset,"Footer RecordCount is not a valid integer".into(),None);
                            }
                        }
                        "App" => match field.as_str() {
                            "Part" => app.part = nonempty(),
                            "BrandLabel" => app.brand_label = nonempty(),
                            "BrandAAIAID" => app.brand_aaia_id = nonempty(),
                            "Qty" | "Quantity" => app.quantity = nonempty(),
                            "Qualifier" | "Qual" => if let Some(q) = app.qualifiers.last_mut() { q.text = nonempty(); },
                            "Note" => if let Some(n) = app.notes.last_mut() { n.text = nonempty(); },
                            _ => {}
                        },
                        _ => {}
                    }
                } else if depth == 1 {
                    if section == "Header" && header_only { return Ok(doc); }
                    if section == "App" { doc.apps.push(std::mem::take(&mut app)); }
                    section.clear();
                }
            }
            Event::Decl(d) => {
                ensure!(!declared && !root && offset == start, "Unexpected XML declaration at line {line}.");
                d.version().context("Invalid XML declaration")?;
                if let Some(encoding) = d.encoding() {
                    let encoding = encoding?;
                    ensure!(encoding.eq_ignore_ascii_case(b"utf-8") || encoding.eq_ignore_ascii_case(b"us-ascii"),
                        "Export the catalog as UTF-8 XML and check it again.");
                }
                declared = true;
            }
            Event::DocType(_) => bail!("This catalog uses a document type declaration. Export plain ACES XML without a DTD."),
            Event::Eof => {
                ensure!(root, "The file is empty or has no ACES XML catalog.");
                ensure!(depth == 0, "The XML ends unexpectedly at line {line}. Export the complete file and try again.");
                break;
            }
            _ => {}
        }
    }
    Ok(doc)
}

fn begin_app_field(
    app: &mut App,
    name: &str,
    attrs: &[Attribute<'_>],
    field: &mut String,
    warnings: &mut Vec<ParseWarning>,
) {
    let attr = |key: &str| {
        attrs
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.as_ref())
    };
    let id = attr("id")
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&v| v > 0);
    let needs_id = matches!(
        name,
        "BaseVehicle" | "PartType" | "PartTerminology" | "Position" | "Qualifier" | "Qual"
    ) || is_vehicle_attr(name);
    if needs_id && id.is_none() {
        app.invalid_fields
            .push(format!("{name} needs a positive numeric ID"));
    }
    if let Some(id) = id {
        match name {
            "BaseVehicle" => assign_id(&mut app.base_vehicle_id, id, name, &mut app.invalid_fields),
            "PartType" | "PartTerminology" => {
                assign_id(&mut app.part_type_id, id, name, &mut app.invalid_fields)
            }
            "Position" => assign_id(&mut app.position_id, id, name, &mut app.invalid_fields),
            "Qual" | "Qualifier" => app.qualifiers.push(QualifierRef {
                qualifier_id: id,
                text: None,
            }),
            tag if is_vehicle_attr(tag) => set_vehicle_attr(app, tag, id),
            _ => {}
        }
    }
    match name {
        "Part" => {
            if let Some(brand) = attr("BrandAAIAID") {
                app.brand_aaia_id = Some(brand.into());
            }
        }
        "Note" => app.notes.push(NoteRef {
            note_id: id,
            text: None,
        }),
        "Qualifier" | "Qual" if id.is_none() => field.clear(),
        _ if !is_known_app_element(name) => {
            app.unrecognized = true;
            push_warning(
                warnings,
                app.location.line,
                app.location.column,
                app.location.byte_offset,
                format!("Unexpected element <{name}> under <App>"),
                Some(app.app_id.clone()),
            );
        }
        _ => {}
    }
}

fn invalid_xml_char(c: char) -> bool {
    (c < ' ' && !matches!(c, '\t' | '\r' | '\n')) || matches!(c, '\u{fffe}' | '\u{ffff}')
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_alphabetic() || matches!(c,'_'|':'))
        && chars.all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.'))
}

// Most values are plain numbers. Borrow the event bytes unless XML entity
// decoding actually needs storage. Only parsed fields outlive the event.
type Attribute<'a> = (&'a str, Cow<'a, str>);

fn attributes<'a>(e: &'a BytesStart<'_>) -> Result<Vec<Attribute<'a>>> {
    e.attributes()
        .map(|attr| {
            let attr = attr?;
            let key = std::str::from_utf8(attr.key.into_inner())?;
            ensure!(
                valid_name(key) && !attr.value.contains(&b'<'),
                "Invalid attribute"
            );
            let value = attr.unescape_value()?;
            ensure!(
                !value.chars().any(invalid_xml_char),
                "Invalid attribute value"
            );
            Ok((key, value))
        })
        .collect()
}

fn assign_id(slot: &mut Option<u32>, value: u32, name: &str, invalid: &mut Vec<String>) {
    if slot.replace(value).is_some() {
        invalid.push(format!("{name} is repeated"));
    }
}

fn push_warning(
    warnings: &mut Vec<ParseWarning>,
    line: u32,
    column: u32,
    byte_offset: u64,
    message: String,
    app_id: Option<String>,
) {
    warnings.push(ParseWarning {
        line,
        column,
        byte_offset,
        message,
        app_id,
    });
}

fn is_known_app_element(tag: &str) -> bool {
    matches!(
        tag,
        "BaseVehicle"
            | "PartType"
            | "Position"
            | "Part"
            | "BrandLabel"
            | "BrandAAIAID"
            | "Qualifier"
            | "Note"
            | "MfrLabel"
            | "Quantity"
            | "Qual"
            | "Qty"
            | "Asset"
            | "Type"
            | "PartTerminology"
            | "DisplayOrder"
            | "MetaData"
    ) || is_vehicle_attr(tag)
}

fn is_known_header_element(tag: &str) -> bool {
    matches!(
        tag,
        "Company"
            | "SenderName"
            | "SenderPhone"
            | "TransferDate"
            | "DocumentTitle"
            | "EffectiveDate"
            | "BrandAAIAID"
            | "ACESVersion"
            | "VcdbVersionDate"
            | "PcdbVersionDate"
            | "QdbVersionDate"
            | "ApprovedFor"
            | "Subscription"
            | "BlankProgram"
            | "MapperVersion"
            | "MapperCompany"
            | "SubmissionType"
            | "MapperEmail"
            | "MapperPhone"
            | "MapperContact"
            | "MapperPhoneExt"
            | "SenderPhoneExt"
            | "MfrCode"
            | "DocFormNumber"
            | "SubBrandAAIAID"
            | "PartsApprovedFor"
    )
}

fn is_vehicle_attr(tag: &str) -> bool {
    matches!(
        tag,
        "SubModel"
            | "Region"
            | "EngineBase"
            | "EngineVIN"
            | "EngineDesignation"
            | "EngineVersion"
            | "ValvesPerEngine"
            | "Aspiration"
            | "CylinderHeadType"
            | "FuelType"
            | "Transmission"
            | "TransmissionControlType"
            | "TransmissionNumSpeeds"
            | "BodyType"
            | "BodyNumDoors"
            | "DriveType"
            | "BrakeType"
            | "BrakeSystem"
            | "SteeringType"
            | "SteeringSystem"
            | "BedType"
            | "BedLength"
            | "WheelBase"
            | "FrontBrakeType"
            | "RearBrakeType"
            | "MfrBodyCode"
    )
}

fn set_vehicle_attr(app: &mut App, tag: &str, id: u32) {
    let slot = match tag {
        "SubModel" => &mut app.sub_model_id,
        "Region" => &mut app.region_id,
        "EngineBase" => &mut app.engine_base_id,
        "EngineVIN" => &mut app.engine_vin_id,
        "EngineDesignation" => &mut app.engine_designation_id,
        "EngineVersion" => &mut app.engine_version_id,
        "ValvesPerEngine" => &mut app.valves_id,
        "Aspiration" => &mut app.aspiration_id,
        "CylinderHeadType" => &mut app.cylinder_head_type_id,
        "FuelType" => &mut app.fuel_type_id,
        "Transmission" => &mut app.transmission_id,
        "TransmissionControlType" => &mut app.transmission_control_type_id,
        "TransmissionNumSpeeds" => &mut app.transmission_num_speeds_id,
        "BodyType" => &mut app.body_type_id,
        "BodyNumDoors" => &mut app.body_num_doors_id,
        "DriveType" => &mut app.drive_type_id,
        "BrakeType" => &mut app.brake_type_id,
        "BrakeSystem" => &mut app.brake_system_id,
        "SteeringType" => &mut app.steering_type_id,
        "SteeringSystem" => &mut app.steering_system_id,
        "BedType" => &mut app.bed_type_id,
        "BedLength" => &mut app.bed_length_id,
        "WheelBase" => &mut app.wheel_base_id,
        "FrontBrakeType" => &mut app.front_brake_type_id,
        "RearBrakeType" => &mut app.rear_brake_type_id,
        "MfrBodyCode" => &mut app.mfr_body_code_id,
        _ => return,
    };
    assign_id(slot, id, tag, &mut app.invalid_fields);
}

fn set_header_field(header: &mut Header, element: &str, text: Option<String>) {
    match element {
        "Company" => header.company = text,
        "SenderName" => header.sender_name = text,
        "SenderPhone" => header.sender_phone = text,
        "TransferDate" => header.transfer_date = text,
        "DocumentTitle" => header.document_title = text,
        "EffectiveDate" => header.effective_date = text,
        "BrandAAIAID" => header.brand_aaia_id = text,
        "ACESVersion" => header.aces_version = text,
        "VcdbVersionDate" => header.vcdb_version_date = text,
        "PcdbVersionDate" => header.pcdb_version_date = text,
        "QdbVersionDate" => header.qdb_version_date = text,
        _ => {}
    }
}
