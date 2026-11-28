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

fn parse_latlon_pair(input: &str) -> Result<(f64, f64)> {
    let mut parts = input.split(',').map(str::trim);
    let lat_text = parts
        .next()
        .ok_or_else(|| CoreError::new("missing latitude"))?;
    let lon_text = parts
        .next()
        .ok_or_else(|| CoreError::new("missing longitude"))?;
    if parts.next().is_some() {
        return Err(CoreError::new("too many coordinates"));
    }

    let lat = lat_text
        .parse::<f64>()
        .map_err(|_| CoreError::new("invalid latitude"))?;
    let lon = lon_text
        .parse::<f64>()
        .map_err(|_| CoreError::new("invalid longitude"))?;
    validate_coords(lat, lon)?;
    Ok((lat, lon))
}

fn query_value<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k == key {
            Some(v)
        } else {
            None
        }
    })
}

/// Parse a `geo:` URI, including the `geo:0,0?q=lat,lon(label)` form
/// used by map applications when sharing a point.
pub fn parse_geo_uri(input: &str) -> Result<GeoCoords> {
    let trimmed = input.trim();
    let rest = trimmed
        .strip_prefix("geo:")
        .or_else(|| trimmed.strip_prefix("GEO:"))
        .ok_or_else(|| CoreError::new("not a geo: URI"))?;

    let (path, query) = match rest.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (rest, None),
    };

    let (path_coords, path_label) = split_label(path);
    if let Ok((lat, lon)) = parse_latlon_pair(path_coords.trim()) {
        if lat != 0.0 || lon != 0.0 {
            return Ok(GeoCoords::new(lat, lon, path_label));
        }
    }

    let query = query.ok_or_else(|| CoreError::new("geo: URI has no coordinates"))?;
    let q = query_value(query, "q").ok_or_else(|| CoreError::new("geo: URI has no coordinates"))?;
    let (q_coords, q_label) = split_label(q);
    let (lat, lon) = parse_latlon_pair(q_coords.trim())?;
    Ok(GeoCoords::new(lat, lon, q_label.or(path_label)))
}

/// Parse manual text input: `46.6247, 7.9916` or `46.6247 7.9916`.
pub fn parse_coords_text(input: &str) -> Result<GeoCoords> {
    let trimmed = input.trim();
    let (lat_text, lon_text) = if let Some((lat, lon)) = trimmed.split_once(',') {
        (lat.trim(), lon.trim())
    } else {
        let mut parts = trimmed.split_whitespace();
        let lat = parts
            .next()
            .ok_or_else(|| CoreError::new("no coordinates"))?;
        let lon = parts
            .next()
            .ok_or_else(|| CoreError::new("missing longitude"))?;
        if parts.next().is_some() {
            return Err(CoreError::new("too many coordinates"));
        }
        (lat, lon)
    };

    let lat = lat_text
        .parse::<f64>()
        .map_err(|_| CoreError::new("invalid latitude"))?;
    let lon = lon_text
        .parse::<f64>()
        .map_err(|_| CoreError::new("invalid longitude"))?;
    validate_coords(lat, lon)?;
    Ok(GeoCoords::new(lat, lon, None))
}

/// One entry point for the UI: a pasted `geo:` URI or manual coordinates.
pub fn parse_location_input(input: &str) -> Result<GeoCoords> {
    let trimmed = input.trim();
    match trimmed.get(..4) {
        Some(prefix) if prefix.eq_ignore_ascii_case("geo:") => parse_geo_uri(trimmed),
        _ => parse_coords_text(trimmed),
    }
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
}
