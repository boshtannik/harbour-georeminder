use serde::{Deserialize, Serialize};

use crate::{CoreError, Result};

/// Mean Earth radius in metres.
const EARTH_RADIUS_M: f64 = 6_371_000.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeoCoords {
    pub lat: f64,
    pub lon: f64,
    pub label: Option<String>,
}

impl GeoCoords {
    pub fn new(lat: f64, lon: f64, label: Option<String>) -> Self {
        Self { lat, lon, label }
    }
}

pub fn valid_lat(lat: f64) -> bool {
    lat.is_finite() && (-90.0..=90.0).contains(&lat)
}

pub fn valid_lon(lon: f64) -> bool {
    lon.is_finite() && (-180.0..=180.0).contains(&lon)
}

pub fn validate_coords(lat: f64, lon: f64) -> Result<()> {
    if !valid_lat(lat) {
        return Err(CoreError::new("latitude out of range"));
    }
    if !valid_lon(lon) {
        return Err(CoreError::new("longitude out of range"));
    }
    Ok(())
}

/// Great-circle distance between two points, in metres.
pub fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let lat1 = lat1.to_radians();
    let lat2 = lat2.to_radians();
    let dlat = lat2 - lat1;
    let dlon = (lon2 - lon1).to_radians();

    let sin_dlat = (dlat / 2.0).sin();
    let sin_dlon = (dlon / 2.0).sin();
    let a = sin_dlat * sin_dlat + lat1.cos() * lat2.cos() * sin_dlon * sin_dlon;

    2.0 * EARTH_RADIUS_M * a.sqrt().asin()
}

fn split_label(input: &str) -> (&str, Option<String>) {
    match input.find('(') {
        Some(index) => {
            let coords = &input[..index];
            let rest = &input[index + 1..];
            let label = rest
                .strip_suffix(')')
                .unwrap_or(rest)
                .trim()
                .to_string();
            (coords, Some(label))
        }
        None => (input, None),
    }
}

fn url_unescape(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len()
                && bytes[i + 1].is_ascii_hexdigit()
                && bytes[i + 2].is_ascii_hexdigit() =>
            {
                let hex = &input[i + 1..i + 3];
                if let Ok(value) = u8::from_str_radix(hex, 16) {
                    out.push(value as char);
                } else {
                    out.push('%');
                }
                i += 3;
            }
            b'+' => {
                out.push(' ');
                i += 1;
            }
            _ => {
                let ch = input[i..].chars().next().expect("non-empty UTF-8 slice");
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

fn query_value<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k.eq_ignore_ascii_case(key) {
            Some(v)
        } else {
            None
        }
    })
}

/// Any `key=value` in a URL or in plain text (`?`, `&`, `#`, `;` separators).
fn find_param<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.split(['?', '&', '#', ';'])
        .filter_map(|part| part.split_once('='))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case(key))
        .map(|(_, value)| value)
}

/// `lat: 46.6` / `широта: 46.6` style values.
fn labelled_value<'a>(text: &'a str, labels: &[&str]) -> Option<&'a str> {
    let lowered = text.to_ascii_lowercase();
    for label in labels {
        if let Some(index) = lowered.find(label) {
            let rest = &text[index + label.len()..];
            let rest = rest.trim_start_matches(|c: char| c == ':' || c == '=' || c.is_whitespace());
            let value = rest
                .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
                .next()
                .unwrap_or("");
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    None
}

fn clean_number(text: &str) -> String {
    text.trim()
        .replace('\u{2212}', "-")
        .replace(['°', 'º', '′', '’', '″', '”', '"', '\''], "")
        .trim()
        .to_string()
}

fn parse_decimal(text: &str) -> Option<f64> {
    let mut cleaned = clean_number(text);
    if cleaned.contains(',') && !cleaned.contains('.') {
        cleaned = cleaned.replace(',', ".");
    }
    cleaned.parse::<f64>().ok()
}

fn is_hemisphere(ch: char) -> bool {
    matches!(ch.to_ascii_uppercase(), 'N' | 'S' | 'E' | 'W')
        || matches!(ch, 'С' | 'с' | 'Ю' | 'ю' | 'В' | 'в' | 'З' | 'з')
}

fn hemisphere_sign(ch: char) -> f64 {
    match ch.to_ascii_uppercase() {
        'S' | 'W' | 'Ю' | 'ю' | 'З' | 'з' => -1.0,
        _ => 1.0,
    }
}

fn is_lat_hemisphere(ch: char) -> bool {
    matches!(ch.to_ascii_uppercase(), 'N' | 'S')
        || matches!(ch, 'С' | 'с' | 'Ю' | 'ю')
}

fn is_lon_hemisphere(ch: char) -> bool {
    matches!(ch.to_ascii_uppercase(), 'E' | 'W')
        || matches!(ch, 'В' | 'в' | 'З' | 'з')
}

fn parse_hemisphere_decimal(text: &str) -> Option<f64> {
    let mut text = text.trim();
    let mut sign = 1.0;
    if let Some(ch) = text.chars().next() {
        if is_hemisphere(ch) {
            sign *= hemisphere_sign(ch);
            text = text[ch.len_utf8()..].trim();
        }
    }
    if let Some(ch) = text.chars().last() {
        if is_hemisphere(ch) {
            sign *= hemisphere_sign(ch);
            text = text[..text.len() - ch.len_utf8()].trim();
        }
    }
    Some(sign * parse_decimal(text)?)
}

fn pair_from_texts(lat_text: &str, lon_text: &str) -> Result<(f64, f64)> {
    let lat = parse_hemisphere_decimal(lat_text)
        .ok_or_else(|| CoreError::new("invalid latitude"))?;
    let lon = parse_hemisphere_decimal(lon_text)
        .ok_or_else(|| CoreError::new("invalid longitude"))?;
    validate_coords(lat, lon)?;
    Ok((lat, lon))
}

fn split_pair_text(input: &str) -> Option<(String, String)> {
    let separators: Vec<char> = if input.contains(';') {
        vec![';', ',']
    } else {
        vec![',', ';']
    };
    for separator in separators {
        let parts: Vec<&str> = input
            .split(separator)
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() == 2 {
            return Some((parts[0].to_string(), parts[1].to_string()));
        }
    }
    let parts: Vec<&str> = input.split_whitespace().collect();
    if parts.len() == 2 {
        return Some((parts[0].to_string(), parts[1].to_string()));
    }
    None
}

/// Parse a `geo:` URI, including the `geo:0,0?q=lat,lon(label)` form
/// used by map applications when sharing a point.
pub fn parse_geo_uri(input: &str) -> Result<GeoCoords> {
    let decoded = url_unescape(input.trim());
    let rest = decoded
        .strip_prefix("geo:")
        .or_else(|| decoded.strip_prefix("GEO:"))
        .ok_or_else(|| CoreError::new("not a geo: URI"))?;

    let (path, query) = match rest.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (rest, None),
    };

    let (path_coords, path_label) = split_label(path);
    if let Some((lat_text, lon_text)) = split_pair_text(path_coords.trim()) {
        if let Ok((lat, lon)) = pair_from_texts(&lat_text, &lon_text) {
            if lat != 0.0 || lon != 0.0 {
                return Ok(GeoCoords::new(lat, lon, path_label));
            }
        }
    }

    let query = query.ok_or_else(|| CoreError::new("geo: URI has no coordinates"))?;
    if let (Some(lat), Some(lon)) = (query_value(query, "mlat"), query_value(query, "mlon")) {
        let (lat, lon) = pair_from_texts(lat, lon)?;
        return Ok(GeoCoords::new(lat, lon, path_label));
    }
    let q = query_value(query, "q")
        .or_else(|| query_value(query, "query"))
        .ok_or_else(|| CoreError::new("geo: URI has no coordinates"))?;
    let (q_coords, q_label) = split_label(q);
    let (lat_text, lon_text) = split_pair_text(q_coords.trim())
        .ok_or_else(|| CoreError::new("geo: URI has no coordinates"))?;
    let (lat, lon) = pair_from_texts(&lat_text, &lon_text)?;
    Ok(GeoCoords::new(lat, lon, q_label.or(path_label)))
}

/// Parse manual decimal input: `46.6247, 7.9916`, `N46.6247 E7.9916`,
/// `46.6247° N, 7.9916° E` or `46,6247;7,9916`.
pub fn parse_coords_text(input: &str) -> Result<GeoCoords> {
    let (lat_text, lon_text) =
        split_pair_text(input).ok_or_else(|| CoreError::new("expected two coordinates"))?;
    let (lat, lon) = pair_from_texts(&lat_text, &lon_text)?;
    Ok(GeoCoords::new(lat, lon, None))
}

fn read_number(chars: &[char], mut index: usize) -> Option<(f64, usize)> {
    while index < chars.len() && chars[index].is_whitespace() {
        index += 1;
    }
    let start = index;
    if index < chars.len() && matches!(chars[index], '-' | '+' | '\u{2212}') {
        index += 1;
    }
    let mut fractional = false;
    while index < chars.len() {
        match chars[index] {
            ch if ch.is_ascii_digit() => index += 1,
            '.' | ',' if !fractional => {
                fractional = true;
                index += 1;
            }
            _ => break,
        }
    }
    if index == start || (index == start + 1 && matches!(chars[start], '-' | '+' | '\u{2212}')) {
        return None;
    }
    let text: String = chars[start..index].iter().collect();
    Some((parse_decimal(&text)?, index))
}

/// One DMS component, e.g. `46°37′29″N` or `N 46°37.5'`.
fn parse_dms_component(chars: &[char], mut index: usize) -> Option<(f64, usize, Option<char>)> {
    while index < chars.len() && (chars[index].is_whitespace() || chars[index] == ',') {
        index += 1;
    }
    let mut prefix = None;
    if index < chars.len() && is_hemisphere(chars[index]) {
        prefix = Some(chars[index]);
        index += 1;
        while index < chars.len() && chars[index].is_whitespace() {
            index += 1;
        }
    }
    let (degrees, mut end) = read_number(chars, index)?;
    let mut value = degrees;
    let has_degree = end < chars.len() && matches!(chars[end], '°' | 'º' | 'd' | 'D');
    if has_degree {
        end += 1;
        while end < chars.len() && chars[end].is_whitespace() {
            end += 1;
        }
        if let Some((minutes, after_minutes)) = read_number(chars, end) {
            let mut cursor = after_minutes;
            while cursor < chars.len() && chars[cursor].is_whitespace() {
                cursor += 1;
            }
            if cursor < chars.len() && matches!(chars[cursor], '′' | '’' | '\'' | 'm' | 'M') {
                value += minutes / 60.0;
                end = cursor + 1;
                while end < chars.len() && chars[end].is_whitespace() {
                    end += 1;
                }
                if let Some((seconds, after_seconds)) = read_number(chars, end) {
                    let mut after = after_seconds;
                    while after < chars.len() && chars[after].is_whitespace() {
                        after += 1;
                    }
                    if after < chars.len() && matches!(chars[after], '″' | '”' | '"' | 's' | 'S') {
                        value += seconds / 3600.0;
                        end = after + 1;
                    }
                }
            }
        }
    }
    while end < chars.len() && chars[end].is_whitespace() {
        end += 1;
    }
    let mut suffix = None;
    if end < chars.len() && is_hemisphere(chars[end]) {
        suffix = Some(chars[end]);
        end += 1;
    }
    if let Some(hemisphere) = suffix.or(prefix) {
        if hemisphere_sign(hemisphere) < 0.0 {
            value = -value.abs();
        }
    }
    Some((value, end, suffix.or(prefix)))
}

/// Degrees/minutes/seconds with `°`, `′`, `″` (or `'`, `"`) and N/S/E/W.
fn parse_dms_coords(input: &str) -> Option<GeoCoords> {
    let chars: Vec<char> = input.chars().collect();
    let (first, mut index, hemi_first) = parse_dms_component(&chars, 0)?;
    while index < chars.len() && (chars[index].is_whitespace() || matches!(chars[index], ',' | ';')) {
        index += 1;
    }
    let (second, end, hemi_second) = parse_dms_component(&chars, index)?;
    let mut tail = end;
    while tail < chars.len() && chars[tail].is_whitespace() {
        tail += 1;
    }
    if tail != chars.len() {
        return None;
    }
    let swapped = hemi_first.is_some_and(is_lon_hemisphere)
        && hemi_second.is_some_and(is_lat_hemisphere);
    let (lat, lon) = if swapped {
        (second, first)
    } else {
        (first, second)
    };
    validate_coords(lat, lon).ok()?;
    Some(GeoCoords::new(lat, lon, None))
}

const GEOHASH_ALPHABET: &[u8] = b"0123456789bcdefghjkmnpqrstuvwxyz";

/// Decode a geohash to the centre of its cell. No network, no dependency.
fn parse_geohash(input: &str) -> Option<(f64, f64)> {
    let hash = input.trim().to_ascii_lowercase();
    if !(4..=12).contains(&hash.len()) || !hash.bytes().any(|byte| byte.is_ascii_lowercase()) {
        return None;
    }
    let (mut lat_min, mut lat_max) = (-90.0, 90.0);
    let (mut lon_min, mut lon_max) = (-180.0, 180.0);
    let mut longitude_bit = true;
    for byte in hash.bytes() {
        let value = GEOHASH_ALPHABET.iter().position(|&candidate| candidate == byte)? as u8;
        for mask in [16u8, 8, 4, 2, 1] {
            let upper = value & mask != 0;
            if longitude_bit {
                let mid = (lon_min + lon_max) / 2.0;
                if upper {
                    lon_min = mid;
                } else {
                    lon_max = mid;
                }
            } else {
                let mid = (lat_min + lat_max) / 2.0;
                if upper {
                    lat_min = mid;
                } else {
                    lat_max = mid;
                }
            }
            longitude_bit = !longitude_bit;
        }
    }
    let lat = (lat_min + lat_max) / 2.0;
    let lon = (lon_min + lon_max) / 2.0;
    validate_coords(lat, lon).ok()?;
    Some((lat, lon))
}

const UTM_BANDS: &[u8] = b"CDEFGHJKLMNPQRSTUVWX";

fn parse_utm_coords(input: &str) -> Option<GeoCoords> {
    let parts: Vec<&str> = input.split_whitespace().collect();
    if parts.len() != 3 {
        return None;
    }
    let zone_band = parts[0].as_bytes();
    let digits: String = zone_band
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .map(|&byte| byte as char)
        .collect();
    let zone: u8 = digits.parse().ok()?;
    if !(1..=60).contains(&zone) {
        return None;
    }
    let band = *zone_band.get(digits.len())?;
    if !UTM_BANDS.contains(&band) {
        return None;
    }
    let easting = parts[1].trim_start_matches(['E', 'e']).parse::<f64>().ok()?;
    let mut northing = parts[2]
        .trim_start_matches(['N', 'n'])
        .parse::<f64>()
        .ok()?;
    if !(0.0..1_000_000.0).contains(&easting) || !(0.0..10_001_000.0).contains(&northing) {
        return None;
    }
    let southern = band <= b'M';
    if southern {
        northing -= 10_000_000.0;
        if northing < 0.0 {
            return None;
        }
    }

    // WGS84 inverse UTM projection (Snyder series, millimetre-level here).
    const A: f64 = 6_378_137.0;
    const F: f64 = 1.0 / 298.257_223_563;
    const E2: f64 = F * (2.0 - F);
    const EP2: f64 = E2 / (1.0 - E2);
    const K0: f64 = 0.999_6;

    let auxiliary = (1.0 - E2).sqrt();
    let e1 = (1.0 - auxiliary) / (1.0 + auxiliary);
    let meridional_arc = northing / K0;
    let mu = meridional_arc
        / (A * (1.0 - E2 / 4.0 - 3.0 * E2.powi(2) / 64.0 - 5.0 * E2.powi(3) / 256.0));
    let phi1 = mu
        + (3.0 * e1 / 2.0 - 27.0 * e1.powi(3) / 32.0) * (2.0 * mu).sin()
        + (21.0 * e1.powi(2) / 16.0 - 55.0 * e1.powi(4) / 32.0) * (4.0 * mu).sin()
        + (151.0 * e1.powi(3) / 96.0) * (6.0 * mu).sin()
        + (1097.0 * e1.powi(4) / 512.0) * (8.0 * mu).sin();
    let sin1 = phi1.sin();
    let c1 = EP2 * phi1.cos().powi(2);
    let t1 = phi1.tan().powi(2);
    let n1 = A / (1.0 - E2 * sin1 * sin1).sqrt();
    let r1 = A * (1.0 - E2) / (1.0 - E2 * sin1 * sin1).powf(1.5);
    let d = (easting - 500_000.0) / (n1 * K0);
    let lat_rad = phi1
        - (n1 * phi1.tan() / r1)
            * (d * d / 2.0
                - (5.0 + 3.0 * t1 + 10.0 * c1 - 4.0 * c1 * c1 - 9.0 * EP2) * d.powi(4) / 24.0
                + (61.0 + 90.0 * t1 + 298.0 * c1 + 45.0 * t1 * t1 - 252.0 * EP2 - 3.0 * c1 * c1)
                    * d.powi(6)
                    / 720.0);
    let central_meridian = ((zone as f64 - 1.0) * 6.0 - 180.0 + 3.0).to_radians();
    let lon_rad = central_meridian
        + (d - (1.0 + 2.0 * t1 + c1) * d.powi(3) / 6.0
            + (5.0 - 2.0 * c1 + 28.0 * t1 - 3.0 * c1 * c1 + 8.0 * EP2 + 24.0 * t1 * t1)
                * d.powi(5)
                / 120.0)
            / phi1.cos();
    let lat = lat_rad.to_degrees();
    let mut lon = lon_rad.to_degrees();
    while lon > 180.0 {
        lon -= 360.0;
    }
    while lon < -180.0 {
        lon += 360.0;
    }
    validate_coords(lat, lon).ok()?;

    let band_index = UTM_BANDS.iter().position(|&candidate| candidate == band)? as f64;
    let band_min = -80.0 + band_index * 8.0;
    let band_max = if band == b'X' { 84.0 } else { band_min + 8.0 };
    if !(band_min - 0.5..=band_max + 0.5).contains(&lat) {
        return None;
    }
    Some(GeoCoords::new(lat, lon, None))
}

fn read_number_at(text: &str, start: usize) -> Option<(f64, usize)> {
    let bytes = text.as_bytes();
    let mut index = start;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    let begin = index;
    if index < bytes.len() && matches!(bytes[index], b'-' | b'+') {
        index += 1;
    }
    let mut fractional = false;
    while index < bytes.len() {
        match bytes[index] {
            b'0'..=b'9' => index += 1,
            b'.' | b',' if !fractional => {
                fractional = true;
                index += 1;
            }
            _ => break,
        }
    }
    if index == begin || (index == begin + 1 && matches!(bytes[begin], b'-' | b'+')) {
        return None;
    }
    Some((parse_decimal(&text[begin..index])?, index))
}

fn pair_at(text: &str, start: usize) -> Option<(f64, f64)> {
    let (lat, mut index) = read_number_at(text, start)?;
    let bytes = text.as_bytes();
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    if index >= bytes.len() || !matches!(bytes[index], b',' | b';' | b'/' | b' ') {
        return None;
    }
    let (lon, _) = read_number_at(text, index + 1)?;
    validate_coords(lat, lon).ok()?;
    Some((lat, lon))
}

/// Coordinate pairs embedded in Google/OSM links and other copied text.
fn parse_map_link(input: &str) -> Option<GeoCoords> {
    let text = url_unescape(input);

    if let Some(index) = text.find('@') {
        if let Some((lat, lon)) = pair_at(&text, index + 1) {
            return Some(GeoCoords::new(lat, lon, None));
        }
    }
    if let Some(index) = text.find("!3d") {
        if let Some((lat, after_lat)) = read_number_at(&text, index + 3) {
            if let Some(offset) = text[after_lat..].find("!4d") {
                if let Some((lon, _)) = read_number_at(&text, after_lat + offset + 3) {
                    if validate_coords(lat, lon).is_ok() {
                        return Some(GeoCoords::new(lat, lon, None));
                    }
                }
            }
        }
    }
    for key in ["q", "query"] {
        if let Some(value) = find_param(&text, key) {
            if let Some((lat, lon)) = pair_at(value, 0) {
                return Some(GeoCoords::new(lat, lon, None));
            }
        }
    }
    if let (Some(lat_text), Some(lon_text)) = (find_param(&text, "mlat"), find_param(&text, "mlon"))
    {
        if let Ok((lat, lon)) = pair_from_texts(lat_text, lon_text) {
            return Some(GeoCoords::new(lat, lon, None));
        }
    }
    if let Some(index) = text.find("#map=") {
        let mut pieces = text[index + 5..].split('/');
        pieces.next(); // zoom
        if let (Some(lat_text), Some(lon_text)) = (pieces.next(), pieces.next()) {
            if let Ok((lat, lon)) = pair_from_texts(lat_text, lon_text) {
                return Some(GeoCoords::new(lat, lon, None));
            }
        }
    }
    if let Some(index) = text.find("geo:") {
        if let Ok(coords) = parse_geo_uri(&text[index..]) {
            return Some(coords);
        }
    }
    None
}

fn parse_key_value_coords(input: &str) -> Option<GeoCoords> {
    let text = url_unescape(input);
    let lat_text = ["lat", "latitude", "широта"]
        .iter()
        .find_map(|key| find_param(&text, key))
        .or_else(|| labelled_value(&text, &["широта", "latitude", "lat"]))?;
    let lon_text = ["lon", "lng", "longitude", "долгота"]
        .iter()
        .find_map(|key| find_param(&text, key))
        .or_else(|| labelled_value(&text, &["долгота", "longitude", "longitude", "lon", "lng"]))?;
    let (lat, lon) = pair_from_texts(lat_text, lon_text).ok()?;
    Some(GeoCoords::new(lat, lon, None))
}

/// One entry point for the UI: everything a map application may copy.
pub fn parse_location_input(input: &str) -> Result<GeoCoords> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(CoreError::new("no coordinates"));
    }
    if let Ok(coords) = parse_geo_uri(trimmed) {
        return Ok(coords);
    }
    if let Some(coords) = parse_map_link(trimmed) {
        return Ok(coords);
    }
    if let Some(coords) = parse_key_value_coords(trimmed) {
        return Ok(coords);
    }
    if let Some(coords) = parse_dms_coords(trimmed) {
        return Ok(coords);
    }
    if let Ok(coords) = parse_coords_text(trimmed) {
        return Ok(coords);
    }
    if let Some((lat, lon)) = parse_geohash(trimmed) {
        return Ok(GeoCoords::new(lat, lon, None));
    }
    if let Some(coords) = parse_utm_coords(trimmed) {
        return Ok(coords);
    }
    Err(CoreError::new("unrecognised coordinate format"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 2.0,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn haversine_one_degree_of_latitude() {
        close(haversine_m(0.0, 0.0, 1.0, 0.0), 111_194.93);
    }

    #[test]
    fn haversine_crosses_antimeridian() {
        close(haversine_m(0.0, 179.9, 0.0, -179.9), 22_238.99);
    }

    #[test]
    fn haversine_near_pole() {
        close(haversine_m(89.9, 0.0, 90.0, 0.0), 11_119.49);
    }

    #[test]
    fn haversine_same_point_is_zero() {
        assert_eq!(haversine_m(46.6247, 7.9916, 46.6247, 7.9916), 0.0);
    }

    #[test]
    fn validation_rejects_bad_latitude() {
        for lat in [91.0, -91.0, f64::NAN, f64::INFINITY] {
            assert!(!valid_lat(lat));
            assert!(validate_coords(lat, 0.0).is_err());
        }
    }

    #[test]
    fn validation_rejects_bad_longitude() {
        for lon in [181.0, -181.0, f64::NAN, f64::NEG_INFINITY] {
            assert!(!valid_lon(lon));
            assert!(validate_coords(0.0, lon).is_err());
        }
    }

    #[test]
    fn validation_accepts_boundaries() {
        assert!(validate_coords(90.0, 180.0).is_ok());
        assert!(validate_coords(-90.0, -180.0).is_ok());
    }

    #[test]
    fn geo_uri_with_direct_coordinates() {
        let coords = parse_geo_uri("geo:46.6247,7.9916?q=ignored").unwrap();
        assert_eq!(coords.lat, 46.6247);
        assert_eq!(coords.lon, 7.9916);
        assert_eq!(coords.label, None);
    }

    #[test]
    fn geo_uri_with_parenthesised_label() {
        let coords = parse_geo_uri("geo:46.6247,7.9916(Дом)").unwrap();
        assert_eq!(coords.label.as_deref(), Some("Дом"));
    }

    #[test]
    fn geo_uri_google_style() {
        let coords = parse_geo_uri("geo:0,0?q=46.6,7.9(Дом)").unwrap();
        assert_eq!(coords.lat, 46.6);
        assert_eq!(coords.lon, 7.9);
        assert_eq!(coords.label.as_deref(), Some("Дом"));
    }

    #[test]
    fn geo_uri_with_zoom_and_other_params() {
        let coords = parse_geo_uri("geo:46.6,7.9?z=15&abc=1").unwrap();
        assert_eq!(coords.lat, 46.6);
        assert_eq!(coords.lon, 7.9);
    }

    #[test]
    fn coords_text_accepts_comma_and_space() {
        let with_comma = parse_coords_text("46.6247, 7.9916").unwrap();
        let with_space = parse_coords_text("46.6247 7.9916").unwrap();
        assert_eq!(with_comma.lat, with_space.lat);
        assert_eq!(with_comma.lon, with_space.lon);
        assert_eq!(with_comma.label, None);
    }

    #[test]
    fn parse_rejects_empty_and_garbage() {
        assert!(parse_location_input("").is_err());
        assert!(parse_location_input("Дом").is_err());
        assert!(parse_location_input("geo:").is_err());
        assert!(parse_location_input("46.6,7.9,10").is_err());
    }

    #[test]
    fn parse_location_input_dispatches_on_prefix() {
        let from_uri = parse_location_input("GEO:46.6,7.9").unwrap();
        let from_text = parse_location_input("46.6, 7.9").unwrap();
        assert_eq!(from_uri.lat, from_text.lat);
        assert_eq!(from_uri.lon, from_text.lon);
    }

    fn parsed(input: &str) -> (f64, f64) {
        let coords = parse_location_input(input)
            .unwrap_or_else(|error| panic!("failed to parse {input:?}: {}", error.message()));
        (coords.lat, coords.lon)
    }

    #[test]
    fn parses_google_maps_position_link() {
        let (lat, lon) = parsed("https://www.google.com/maps/@46.6247,7.9916,15z");
        assert!((lat - 46.6247).abs() < 1e-6);
        assert!((lon - 7.9916).abs() < 1e-6);
    }

    #[test]
    fn parses_google_place_url() {
        let (lat, lon) = parsed(
            "https://www.google.com/maps/place/Dom/data=!3d46.6247!4d7.9916?hl=ru",
        );
        assert!((lat - 46.6247).abs() < 1e-6);
        assert!((lon - 7.9916).abs() < 1e-6);
    }

    #[test]
    fn parses_osm_links() {
        for input in [
            "https://www.openstreetmap.org/#map=15/46.6247/7.9916",
            "https://www.openstreetmap.org/?mlat=46.6247&mlon=7.9916#map=15/46.6/7.9",
        ] {
            let (lat, lon) = parsed(input);
            assert!((lat - 46.6247).abs() < 1e-6, "input: {input}");
            assert!((lon - 7.9916).abs() < 1e-6, "input: {input}");
        }
    }

    #[test]
    fn parses_encoded_query_and_geo_link_in_text() {
        let (lat, lon) = parsed("https://maps.google.com/?q=46.6%2C7.9");
        assert!((lat - 46.6).abs() < 1e-6);
        assert!((lon - 7.9).abs() < 1e-6);
        let (lat, lon) = parsed("Смотри: geo:46.6247,7.9916?z=15");
        assert!((lat - 46.6247).abs() < 1e-6);
        assert!((lon - 7.9916).abs() < 1e-6);
    }

    #[test]
    fn parses_dms_with_unicode_symbols() {
        let (lat, lon) = parsed("46°37′29″N 7°59′30″E");
        assert!((lat - 46.62472).abs() < 0.001);
        assert!((lon - 7.99167).abs() < 0.001);
    }

    #[test]
    fn parses_dms_with_decimal_minutes_and_prefixes() {
        let (lat, lon) = parsed("N 46°37.482′ E 7°59.496′");
        assert!((lat - 46.6247).abs() < 0.001);
        assert!((lon - 7.9916).abs() < 0.001);
    }

    #[test]
    fn parses_hemisphere_decimal_pair() {
        for input in [
            "46.6247° N, 7.9916° E",
            "N46.6247 E7.9916",
            "46,6247;7,9916",
        ] {
            let (lat, lon) = parsed(input);
            assert!((lat - 46.6247).abs() < 1e-6, "input: {input}");
            assert!((lon - 7.9916).abs() < 1e-6, "input: {input}");
        }
        let (lat, lon) = parsed("46.6247° S, 7.9916° W");
        assert!((lat + 46.6247).abs() < 1e-6);
        assert!((lon + 7.9916).abs() < 1e-6);
    }

    #[test]
    fn parses_key_value_text() {
        for input in [
            "lat=46.6247&lon=7.9916",
            "latitude: 46.6247 longitude: 7.9916",
            "широта: 46.6247 долгота: 7.9916",
        ] {
            let (lat, lon) = parsed(input);
            assert!((lat - 46.6247).abs() < 1e-6, "input: {input}");
            assert!((lon - 7.9916).abs() < 1e-6, "input: {input}");
        }
    }

    #[test]
    fn parses_geohash_center() {
        let (lat, lon) = parsed("u0qj944rhwe");
        assert!((lat - 47.38527).abs() < 0.001);
        assert!((lon - 8.48473).abs() < 0.001);
    }

    #[test]
    fn parses_utm_coordinates() {
        let (lat, lon) = parsed("33T 485234 5183456");
        assert!((lat - 46.80449).abs() < 0.001);
        assert!((lon - 14.80648).abs() < 0.001);
    }

    #[test]
    fn rejects_text_without_a_coordinate_pair() {
        for input in ["46.6,7.9,10", "https://example.com", "Просто адрес"] {
            assert!(
                parse_location_input(input).is_err(),
                "unexpectedly parsed {input:?}"
            );
        }
    }
}
