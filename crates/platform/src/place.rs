//! Safe build: where this PC roughly is, for the weather. Windows finds it and asks the user first. What leaves this file is
//! rounded to a tenth of a degree, some 11 km, and nobody writes it down.
use windows::Devices::Geolocation::*;
use windows::Foundation::TimeSpan;
use windows_future::IAsyncOperation;

pub struct Asked(IAsyncOperation<GeolocationAccessStatus>);

/// Windows shows its question only when this comes from the thread of the interface. It asks once; later it just answers.
pub fn ask() -> Option<Asked> {
    Geolocator::RequestAccessAsync().ok().map(Asked)
}

/// Takes a while, so not for the interface. `None`: not allowed, switched off, or not to be found.
pub fn rough(asked: Asked) -> Option<(f64, f64)> {
    const SECOND: i64 = 10_000_000;
    if asked.0.join().ok()? != GeolocationAccessStatus::Allowed {
        return None;
    }
    let g = Geolocator::new().ok()?;
    g.SetDesiredAccuracy(PositionAccuracy::Default).ok()?;
    let found = g.GetGeopositionAsyncWithAgeAndTimeout(TimeSpan { Duration: 3 * 3600 * SECOND }, TimeSpan { Duration: 20 * SECOND }).ok()?.join().ok()?;
    let p = found.Coordinate().ok()?.Point().ok()?.Position().ok()?;
    Some((blur(p.Latitude), blur(p.Longitude)))
}
fn blur(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    #[test]
    fn rounded_before_it_leaves() {
        assert_eq!(super::blur(25.03396), 25.0);
        assert_eq!(super::blur(121.56447), 121.6);
        assert_eq!(super::blur(-33.8688), -33.9);
    }
}
