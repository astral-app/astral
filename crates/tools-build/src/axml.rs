const XML: u16 = 0x0003;
const STRING_POOL: u16 = 0x0001;
const START_ELEMENT: u16 = 0x0102;
const END_ELEMENT: u16 = 0x0103;
const UTF8_FLAG: u32 = 0x100;
const NO_INDEX: u32 = u32::MAX;
const ATTRIBUTE_SIZE: usize = 20;
const ELEMENT_HEADER: usize = 16;
const ELEMENT_BODY: usize = 20;
const STRING_TYPE: u8 = 0x03;

pub(crate) fn u16_at(bytes: &[u8], at: usize) -> Result<u16, String> {
    bytes
        .get(at..at + 2)
        .map(|slice| u16::from_le_bytes([slice[0], slice[1]]))
        .ok_or_else(|| format!("manifest ends before byte {at}"))
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> Result<u32, String> {
    bytes
        .get(at..at + 4)
        .map(|slice| u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        .ok_or_else(|| format!("manifest ends before byte {at}"))
}

pub(crate) fn put_u16(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

pub(crate) fn put_u32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

pub(crate) struct Pool {
    pub(crate) strings: Vec<String>,
}

fn utf8_length(bytes: &[u8], at: usize) -> (usize, usize) {
    let first = usize::from(bytes[at]);

    if first & 0x80 == 0 {
        (first, 1)
    } else {
        (((first & 0x7F) << 8) | usize::from(bytes[at + 1]), 2)
    }
}

fn utf16_length(bytes: &[u8], at: usize) -> Result<(usize, usize), String> {
    let first = usize::from(u16_at(bytes, at)?);

    if first & 0x8000 == 0 {
        Ok((first, 2))
    } else {
        Ok((
            ((first & 0x7FFF) << 16) | usize::from(u16_at(bytes, at + 2)?),
            4,
        ))
    }
}

fn read_string(data: &[u8], at: usize, utf8: bool) -> Result<String, String> {
    if utf8 {
        let (_, skip_chars) = utf8_length(data, at);
        let (length, skip_bytes) = utf8_length(data, at + skip_chars);
        let start = at + skip_chars + skip_bytes;
        let slice = data
            .get(start..start + length)
            .ok_or("string runs past the pool")?;
        return Ok(String::from_utf8_lossy(slice).into_owned());
    }

    let (length, skip) = utf16_length(data, at)?;
    let units = (0..length)
        .map(|index| u16_at(data, at + skip + index * 2))
        .collect::<Result<Vec<u16>, String>>()?;

    Ok(String::from_utf16_lossy(&units))
}

pub fn encode_string(text: &str, utf8: bool) -> Vec<u8> {
    let mut encoded = Vec::new();

    if utf8 {
        let push_length = |encoded: &mut Vec<u8>, length: usize| {
            if length > 0x7F {
                encoded.push(0x80 | ((length >> 8) as u8));
            }

            encoded.push((length & 0xFF) as u8);
        };

        push_length(&mut encoded, text.chars().count());
        push_length(&mut encoded, text.len());
        encoded.extend_from_slice(text.as_bytes());
        encoded.push(0);
    } else {
        let units: Vec<u16> = text.encode_utf16().collect();
        encoded.extend_from_slice(&(units.len() as u16).to_le_bytes());

        for unit in units {
            encoded.extend_from_slice(&unit.to_le_bytes());
        }

        encoded.extend_from_slice(&0u16.to_le_bytes());
    }

    encoded
}

pub(crate) fn read_pool(chunk: &[u8]) -> Result<Pool, String> {
    let header = usize::from(u16_at(chunk, 2)?);
    let count = u32_at(chunk, 8)? as usize;
    let utf8 = u32_at(chunk, 16)? & UTF8_FLAG != 0;
    let strings_start = u32_at(chunk, 20)? as usize;
    let strings = (0..count)
        .map(|index| {
            read_string(
                &chunk[strings_start..],
                u32_at(chunk, header + index * 4)? as usize,
                utf8,
            )
        })
        .collect::<Result<Vec<String>, String>>()?;

    Ok(Pool { strings })
}

pub(crate) fn append_string(chunk: &[u8], text: &str) -> Result<Vec<u8>, String> {
    let header = usize::from(u16_at(chunk, 2)?);
    let size = u32_at(chunk, 4)? as usize;
    let count = u32_at(chunk, 8)? as usize;
    let style_count = u32_at(chunk, 12)? as usize;
    let utf8 = u32_at(chunk, 16)? & UTF8_FLAG != 0;
    let strings_start = u32_at(chunk, 20)? as usize;
    let styles_start = u32_at(chunk, 24)? as usize;
    let offsets_end = header + count * 4;
    let style_offsets_end = offsets_end + style_count * 4;

    let strings_end = if styles_start == 0 {
        size
    } else {
        styles_start
    };

    let mut data = chunk[strings_start..strings_end].to_vec();
    let new_offset = data.len() as u32;
    data.extend(encode_string(text, utf8));

    while !data.len().is_multiple_of(4) {
        data.push(0);
    }

    let mut rebuilt = chunk[..offsets_end].to_vec();
    rebuilt.extend_from_slice(&new_offset.to_le_bytes());
    rebuilt.extend_from_slice(&chunk[offsets_end..style_offsets_end]);
    let new_strings_start = rebuilt.len();
    rebuilt.extend(data);
    let new_styles_start = if styles_start == 0 { 0 } else { rebuilt.len() };

    if styles_start != 0 {
        rebuilt.extend_from_slice(&chunk[styles_start..size]);
    }

    let rebuilt_size = rebuilt.len() as u32;
    put_u32(&mut rebuilt, 4, rebuilt_size);
    put_u32(&mut rebuilt, 8, (count + 1) as u32);
    put_u32(&mut rebuilt, 20, new_strings_start as u32);
    put_u32(&mut rebuilt, 24, new_styles_start as u32);

    Ok(rebuilt)
}

struct Element {
    start: usize,
    end: usize,
    kind: u16,
    name: String,
    attributes: Vec<(String, Option<String>, usize)>,
}

fn string_at(pool: &Pool, index: u32) -> Option<String> {
    (index != NO_INDEX)
        .then(|| pool.strings.get(index as usize).cloned())
        .flatten()
}

fn elements(manifest: &[u8], from: usize, pool: &Pool) -> Result<Vec<Element>, String> {
    let mut found = Vec::new();
    let mut at = from;

    while at + 8 <= manifest.len() {
        let kind = u16_at(manifest, at)?;
        let size = u32_at(manifest, at + 4)? as usize;

        if size < 8 || at + size > manifest.len() {
            return Err(format!("manifest chunk at {at} has a bad size"));
        }

        if kind == START_ELEMENT || kind == END_ELEMENT {
            let name =
                string_at(pool, u32_at(manifest, at + ELEMENT_HEADER + 4)?).unwrap_or_default();
            let mut attributes = Vec::new();

            if kind == START_ELEMENT {
                let attribute_start = usize::from(u16_at(manifest, at + ELEMENT_HEADER + 8)?);
                let count = usize::from(u16_at(manifest, at + ELEMENT_HEADER + 12)?);

                for index in 0..count {
                    let offset = at + ELEMENT_HEADER + attribute_start + index * ATTRIBUTE_SIZE;
                    let attribute =
                        string_at(pool, u32_at(manifest, offset + 4)?).unwrap_or_default();
                    let value = string_at(pool, u32_at(manifest, offset + 8)?);
                    attributes.push((attribute, value, offset));
                }
            }

            found.push(Element {
                start: at,
                end: at + size,
                kind,
                name,
                attributes,
            });
        }

        at += size;
    }

    Ok(found)
}

fn value<'a>(element: &'a Element, attribute: &str) -> Option<&'a str> {
    element
        .attributes
        .iter()
        .find(|(name, _, _)| name == attribute)
        .and_then(|(_, value, _)| value.as_deref())
}

fn subtree_end(elements: &[Element], start: usize) -> Option<usize> {
    let mut depth = 0usize;

    for (index, element) in elements.iter().enumerate().skip(start) {
        if element.kind == START_ELEMENT {
            depth += 1;
        } else {
            depth -= 1;

            if depth == 0 {
                return Some(index);
            }
        }
    }

    None
}

fn scheme_only_data(manifest: &[u8], data: &Element, scheme_index: u32) -> Option<Vec<u8>> {
    let (_, _, offset) = data
        .attributes
        .iter()
        .find(|(name, _, _)| name == "scheme")?;
    let mut chunk = manifest[data.start..data.start + ELEMENT_HEADER + ELEMENT_BODY].to_vec();
    let mut attribute = manifest[*offset..*offset + ATTRIBUTE_SIZE].to_vec();
    put_u32(&mut attribute, 8, scheme_index);
    attribute[15] = STRING_TYPE;
    put_u32(&mut attribute, 16, scheme_index);
    chunk.extend(attribute);
    let size = chunk.len() as u32;
    put_u32(&mut chunk, 4, size);
    put_u16(&mut chunk, ELEMENT_HEADER + 8, ELEMENT_BODY as u16);
    put_u16(&mut chunk, ELEMENT_HEADER + 12, 1);
    put_u16(&mut chunk, ELEMENT_HEADER + 14, 0);
    put_u16(&mut chunk, ELEMENT_HEADER + 16, 0);
    put_u16(&mut chunk, ELEMENT_HEADER + 18, 0);

    Some(chunk)
}

pub fn add_scheme_filter(
    manifest: &[u8],
    activity: &str,
    scheme: &str,
) -> Result<Option<Vec<u8>>, String> {
    if u16_at(manifest, 0)? != XML || u16_at(manifest, 8)? != STRING_POOL {
        return Err("not a binary Android manifest".into());
    }

    let pool_size = u32_at(manifest, 12)? as usize;
    let pool_chunk = manifest
        .get(8..8 + pool_size)
        .ok_or("string pool runs past the manifest")?;
    let pool = read_pool(pool_chunk)?;
    let listed = elements(manifest, 8 + pool_size, &pool)?;

    if listed
        .iter()
        .any(|element| element.name == "data" && value(element, "scheme") == Some(scheme))
    {
        return Ok(None);
    }

    let activity_start = listed
        .iter()
        .position(|element| {
            element.kind == START_ELEMENT
                && element.name == "activity"
                && value(element, "name") == Some(activity)
        })
        .ok_or_else(|| format!("no {activity} in the manifest"))?;
    let activity_end = subtree_end(&listed, activity_start).ok_or("unclosed activity")?;

    let browsable = |range: &[Element]| {
        range
            .iter()
            .any(|element| value(element, "name") == Some("android.intent.category.BROWSABLE"))
            && range.iter().any(|element| {
                element.name == "data"
                    && value(element, "scheme").is_some_and(|scheme| !scheme.starts_with("http"))
            })
    };

    let (filter_start, filter_end) = (activity_start..activity_end)
        .filter(|index| {
            listed[*index].kind == START_ELEMENT && listed[*index].name == "intent-filter"
        })
        .filter_map(|index| subtree_end(&listed, index).map(|end| (index, end)))
        .find(|(start, end)| browsable(&listed[*start..=*end]))
        .ok_or("no browsable intent filter to copy")?;
    let rebuilt_pool = append_string(pool_chunk, scheme)?;
    let scheme_index = pool.strings.len() as u32;
    let template = &listed[filter_start..=filter_end];
    let data = template
        .iter()
        .find(|element| element.name == "data" && element.kind == START_ELEMENT)
        .ok_or("filter has no data")?;
    let data_end = &listed[filter_start
        + template
            .iter()
            .position(|element| std::ptr::eq(element, data))
            .ok_or("lost data")?
        + 1];
    let mut filter = Vec::new();
    filter.extend_from_slice(&manifest[template[0].start..template[0].end]);

    for element in &template[1..template.len() - 1] {
        if element.name != "data" {
            filter.extend_from_slice(&manifest[element.start..element.end]);
        }
    }

    filter.extend(scheme_only_data(manifest, data, scheme_index).ok_or("data has no scheme")?);
    filter.extend_from_slice(&manifest[data_end.start..data_end.end]);
    let closing = &template[template.len() - 1];
    filter.extend_from_slice(&manifest[closing.start..closing.end]);
    let insert_at = template[0].start;
    let mut patched = manifest[..8].to_vec();
    patched.extend(rebuilt_pool);
    patched.extend_from_slice(&manifest[8 + pool_size..insert_at]);
    patched.extend(filter);
    patched.extend_from_slice(&manifest[insert_at..]);
    let total = patched.len() as u32;
    put_u32(&mut patched, 4, total);

    Ok(Some(patched))
}

const INT_TYPE: u8 = 0x10;
const WEB_LINK: [&str; 3] = ["scheme", "host", "pathPattern"];
const ICON_ATTRIBUTES: [&str; 2] = ["icon", "roundIcon"];

struct Parsed<'a> {
    pool_chunk: &'a [u8],
    pool: Pool,
    elements: Vec<Element>,
    body_start: usize,
}

fn parse(manifest: &[u8]) -> Result<Parsed<'_>, String> {
    if u16_at(manifest, 0)? != XML || u16_at(manifest, 8)? != STRING_POOL {
        return Err("not a binary Android manifest".into());
    }

    let pool_size = u32_at(manifest, 12)? as usize;
    let pool_chunk = manifest
        .get(8..8 + pool_size)
        .ok_or("string pool runs past the manifest")?;
    let pool = read_pool(pool_chunk)?;
    let elements = elements(manifest, 8 + pool_size, &pool)?;

    Ok(Parsed {
        pool_chunk,
        pool,
        elements,
        body_start: 8 + pool_size,
    })
}

fn assemble(manifest: &[u8], pool_chunk: &[u8], body: &[u8]) -> Vec<u8> {
    let mut assembled = manifest[..8].to_vec();
    assembled.extend_from_slice(pool_chunk);
    assembled.extend_from_slice(body);
    let total = assembled.len() as u32;
    put_u32(&mut assembled, 4, total);

    assembled
}

fn attribute_offset(element: &Element, attribute: &str) -> Option<usize> {
    element
        .attributes
        .iter()
        .find(|(name, _, _)| name == attribute)
        .map(|(_, _, offset)| *offset)
}

fn start_element<'a>(elements: &'a [Element], name: &str) -> Option<(usize, &'a Element)> {
    elements
        .iter()
        .enumerate()
        .find(|(_, element)| element.kind == START_ELEMENT && element.name == name)
}

fn set_string_value(attribute: &mut [u8], index: u32) {
    put_u32(attribute, 8, index);
    attribute[15] = STRING_TYPE;
    put_u32(attribute, 16, index);
}

pub fn raise_min_sdk(manifest: &[u8], minimum: u32) -> Result<Vec<u8>, String> {
    let parsed = parse(manifest)?;
    let (_, sdk) =
        start_element(&parsed.elements, "uses-sdk").ok_or("the manifest has no uses-sdk")?;
    let offset = attribute_offset(sdk, "minSdkVersion").ok_or("uses-sdk has no minSdkVersion")?;

    if manifest[offset + 15] != INT_TYPE {
        return Err("minSdkVersion is not an integer".into());
    }

    let mut patched = manifest.to_vec();

    if u32_at(manifest, offset + 16)? < minimum {
        put_u32(&mut patched, offset + 16, minimum);
    }

    Ok(patched)
}

pub fn replace_attribute(
    manifest: &[u8],
    element: &str,
    attribute: &str,
    value: &str,
) -> Result<(Vec<u8>, Option<String>), String> {
    let parsed = parse(manifest)?;
    let (_, found) = start_element(&parsed.elements, element)
        .ok_or_else(|| format!("the manifest has no {element}"))?;
    let offset = attribute_offset(found, attribute)
        .ok_or_else(|| format!("{element} has no {attribute}"))?;
    let previous = found
        .attributes
        .iter()
        .find(|(name, _, _)| name == attribute)
        .and_then(|(_, previous, _)| previous.clone());
    let index = parsed.pool.strings.len() as u32;
    let pool_chunk = append_string(parsed.pool_chunk, value)?;
    let mut body = manifest[parsed.body_start..].to_vec();
    let relative = offset - parsed.body_start;
    set_string_value(&mut body[relative..relative + ATTRIBUTE_SIZE], index);

    Ok((assemble(manifest, &pool_chunk, &body), previous))
}

fn named_meta_data(elements: &[Element]) -> Option<(usize, &Element)> {
    elements.iter().enumerate().find(|(_, element)| {
        element.kind == START_ELEMENT
            && element.name == "meta-data"
            && element.attributes.len() == 2
            && attribute_offset(element, "name").is_some()
            && attribute_offset(element, "value").is_some()
    })
}

pub fn add_meta_data(manifest: &[u8], name: &str, value: &str) -> Result<Vec<u8>, String> {
    let parsed = parse(manifest)?;
    let (application, _) =
        start_element(&parsed.elements, "application").ok_or("the manifest has no application")?;
    let application_end =
        subtree_end(&parsed.elements, application).ok_or("unclosed application")?;
    let (template_index, template) =
        named_meta_data(&parsed.elements).ok_or("the manifest has no meta-data to copy")?;
    let template_end = &parsed.elements
        [subtree_end(&parsed.elements, template_index).ok_or("unclosed meta-data")?];
    let name_index = parsed.pool.strings.len() as u32;
    let pool_chunk = append_string(&append_string(parsed.pool_chunk, name)?, value)?;
    let mut element = manifest[template.start..template.end].to_vec();

    for (attribute, index) in [("name", name_index), ("value", name_index + 1)] {
        let offset = attribute_offset(template, attribute).ok_or("meta-data lost an attribute")?
            - template.start;
        set_string_value(&mut element[offset..offset + ATTRIBUTE_SIZE], index);
    }

    element.extend_from_slice(&manifest[template_end.start..template_end.end]);
    let insert_at = parsed.elements[application_end].start - parsed.body_start;
    let mut body = manifest[parsed.body_start..].to_vec();
    body.splice(insert_at..insert_at, element);

    Ok(assemble(manifest, &pool_chunk, &body))
}

fn single_permission(elements: &[Element]) -> Option<(usize, &Element)> {
    elements.iter().enumerate().find(|(_, element)| {
        element.kind == START_ELEMENT
            && element.name == "uses-permission"
            && element.attributes.len() == 1
            && attribute_offset(element, "name").is_some()
    })
}

pub fn add_permissions(manifest: &[u8], names: &[&str]) -> Result<Vec<u8>, String> {
    let parsed = parse(manifest)?;
    let requested = attribute_values(manifest, "uses-permission", "name")?;
    let (index, template) =
        single_permission(&parsed.elements).ok_or("the manifest has no permission to copy")?;
    let end = &parsed.elements
        [subtree_end(&parsed.elements, index).ok_or("unclosed uses-permission")?];
    let offset = attribute_offset(template, "name").ok_or("the permission lost its name")?
        - template.start;
    let missing = names
        .iter()
        .filter(|name| !requested.iter().any(|known| known == *name));
    let mut pool_chunk = parsed.pool_chunk.to_vec();
    let mut added = Vec::new();

    for (string, name) in (parsed.pool.strings.len() as u32..).zip(missing) {
        pool_chunk = append_string(&pool_chunk, name)?;
        let mut permission = manifest[template.start..template.end].to_vec();
        set_string_value(&mut permission[offset..offset + ATTRIBUTE_SIZE], string);
        added.extend(permission);
        added.extend_from_slice(&manifest[end.start..end.end]);
    }

    let insert_at = template.start - parsed.body_start;
    let mut body = manifest[parsed.body_start..].to_vec();
    body.splice(insert_at..insert_at, added);

    Ok(assemble(manifest, &pool_chunk, &body))
}

fn verified_filter(elements: &[Element]) -> Option<(usize, usize)> {
    elements
        .iter()
        .enumerate()
        .filter(|(_, element)| {
            element.kind == START_ELEMENT
                && element.name == "intent-filter"
                && attribute_offset(element, "autoVerify").is_some()
        })
        .filter_map(|(start, _)| Some((start, subtree_end(elements, start)?)))
        .find(|(start, end)| web_data(&elements[*start..=*end]).is_some())
}

fn web_data(filter: &[Element]) -> Option<usize> {
    filter.iter().position(|element| {
        element.kind == START_ELEMENT
            && element.name == "data"
            && element.attributes.len() == WEB_LINK.len()
            && value(element, "scheme") == Some("https")
            && WEB_LINK
                .iter()
                .all(|attribute| attribute_offset(element, attribute).is_some())
    })
}

/// Adds a filter for `host` beside the one the app already verifies, so Android opens the pages that match
/// `patterns` in the app. `None` when the app verifies no web links, or already lists `host`.
pub fn add_web_links(
    manifest: &[u8],
    host: &str,
    patterns: &[String],
) -> Result<Option<Vec<u8>>, String> {
    let parsed = parse(manifest)?;

    if parsed
        .elements
        .iter()
        .any(|element| value(element, "host") == Some(host))
    {
        return Ok(None);
    }

    let Some((first, last)) = verified_filter(&parsed.elements) else {
        return Ok(None);
    };

    let filter = &parsed.elements[first..=last];
    let data = web_data(filter).ok_or("the verified filter lost its web link")?;
    let template = &filter[data];
    let host_index = parsed.pool.strings.len() as u32;
    let mut pool_chunk = append_string(parsed.pool_chunk, host)?;
    let mut added = manifest[filter[0].start..filter[0].end].to_vec();

    for element in &filter[1..filter.len() - 1] {
        if element.name != "data" {
            added.extend_from_slice(&manifest[element.start..element.end]);
        }
    }

    for (index, pattern) in (host_index + 1..).zip(patterns) {
        pool_chunk = append_string(&pool_chunk, pattern)?;
        let mut link = manifest[template.start..template.end].to_vec();

        for (attribute, text) in [("host", host_index), ("pathPattern", index)] {
            let offset = attribute_offset(template, attribute)
                .ok_or("the web link lost an attribute")?
                - template.start;
            set_string_value(&mut link[offset..offset + ATTRIBUTE_SIZE], text);
        }

        added.extend(link);
        added.extend_from_slice(&manifest[filter[data + 1].start..filter[data + 1].end]);
    }

    let closing = &filter[filter.len() - 1];
    added.extend_from_slice(&manifest[closing.start..closing.end]);
    let insert_at = closing.end - parsed.body_start;
    let mut body = manifest[parsed.body_start..].to_vec();
    body.splice(insert_at..insert_at, added);

    Ok(Some(assemble(manifest, &pool_chunk, &body)))
}

fn launcher_alias(elements: &[Element]) -> Option<(usize, usize)> {
    elements
        .iter()
        .enumerate()
        .filter(|(_, element)| {
            element.kind == START_ELEMENT
                && element.name == "activity-alias"
                && ["name", "enabled", "icon", "targetActivity"]
                    .iter()
                    .all(|attribute| attribute_offset(element, attribute).is_some())
        })
        .filter_map(|(start, _)| Some((start, subtree_end(elements, start)?)))
        .find(|(start, end)| {
            elements[*start..=*end]
                .iter()
                .any(|element| value(element, "name") == Some("android.intent.category.LAUNCHER"))
        })
}

pub fn add_launcher_aliases(
    manifest: &[u8],
    aliases: &[(&str, u32)],
) -> Result<Option<Vec<u8>>, String> {
    let parsed = parse(manifest)?;

    let Some((first, last)) = launcher_alias(&parsed.elements) else {
        return Ok(None);
    };

    let template = &parsed.elements[first];
    let (start, end) = (template.start, parsed.elements[last].end);
    let mut pool_chunk = parsed.pool_chunk.to_vec();
    let mut added = Vec::new();

    for (index, (name, icon)) in aliases.iter().enumerate() {
        pool_chunk = append_string(&pool_chunk, name)?;
        let mut alias = manifest[start..end].to_vec();

        let mut attribute = |name: &str, change: &dyn Fn(&mut [u8])| {
            if let Some(offset) = attribute_offset(template, name) {
                change(&mut alias[offset - start..offset - start + ATTRIBUTE_SIZE]);
            }
        };

        attribute("name", &|bytes| {
            set_string_value(bytes, (parsed.pool.strings.len() + index) as u32);
        });
        attribute("enabled", &|bytes| put_u32(bytes, 16, 0));

        for name in ICON_ATTRIBUTES {
            attribute(name, &|bytes| put_u32(bytes, 16, *icon));
        }

        added.extend(alias);
    }

    let insert_at = end - parsed.body_start;
    let mut body = manifest[parsed.body_start..].to_vec();
    body.splice(insert_at..insert_at, added);

    Ok(Some(assemble(manifest, &pool_chunk, &body)))
}

pub fn attribute_values(
    manifest: &[u8],
    element: &str,
    attribute: &str,
) -> Result<Vec<String>, String> {
    Ok(parse(manifest)?
        .elements
        .iter()
        .filter(|found| found.kind == START_ELEMENT && found.name == element)
        .filter_map(|found| value(found, attribute).map(str::to_owned))
        .collect())
}

pub fn integer_attribute(
    manifest: &[u8],
    element: &str,
    attribute: &str,
) -> Result<Option<u32>, String> {
    let parsed = parse(manifest)?;

    let Some((_, found)) = start_element(&parsed.elements, element) else {
        return Ok(None);
    };

    match attribute_offset(found, attribute) {
        Some(offset) if manifest[offset + 15] == INT_TYPE => {
            u32_at(manifest, offset + 16).map(Some)
        }
        _ => Ok(None),
    }
}
