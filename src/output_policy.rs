//! The caller supplies verified end-to-end capabilities for the selected mode.
//! Planning an output does not prove that the connector has switched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Range {
    Sdr,
    Pq,
    Hlg,
    Hdr10Plus,
    DolbyVision,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Sdr,
    Hdr10,
    Hdr10Plus,
    Hlg,
    DolbyVision { compatible: Option<Base> },
    Unknown,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    Sdr,
    Hdr10,
    Hlg,
}
#[derive(Debug, Default)]
pub struct Capabilities {
    pub pq: bool,
    pub hlg: bool,
    pub hdr10_plus: bool,
    /// Verified for the specific DV profile and decoder.
    pub dolby_vision: bool,
    pub pq_to_sdr: bool,
    pub hlg_to_sdr: bool,
    pub hlg_to_pq: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conversion {
    Native,
    CompatibleBase,
    ToneMapSdr,
    HlgToPq,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub output: Range,
    pub conversion: Conversion,
    pub base_only: bool,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    MissingMetadata,
    UnsupportedProfile,
    NoConversion,
}
pub fn match_source(source: Source, caps: &Capabilities) -> Result<Plan, Error> {
    use Conversion::*;
    let native = |output| {
        Ok(Plan {
            output,
            conversion: Native,
            base_only: false,
        })
    };
    let (base, base_only) = match source {
        Source::Unknown => return Err(Error::MissingMetadata),
        Source::Sdr => return native(Range::Sdr),
        Source::Hdr10 => (Base::Hdr10, false),
        Source::Hlg => (Base::Hlg, false),
        Source::Hdr10Plus if caps.pq && caps.hdr10_plus => return native(Range::Hdr10Plus),
        Source::Hdr10Plus => (Base::Hdr10, true),
        Source::DolbyVision { .. } if caps.dolby_vision => return native(Range::DolbyVision),
        Source::DolbyVision { compatible } => (compatible.ok_or(Error::UnsupportedProfile)?, true),
    };
    let direct = if base_only { CompatibleBase } else { Native };
    let (output, conversion) = match base {
        Base::Sdr => (Range::Sdr, direct),
        Base::Hdr10 if caps.pq => (Range::Pq, direct),
        Base::Hlg if caps.hlg => (Range::Hlg, direct),
        Base::Hlg if caps.pq && caps.hlg_to_pq => (Range::Pq, HlgToPq),
        Base::Hdr10 if caps.pq_to_sdr => (Range::Sdr, ToneMapSdr),
        Base::Hlg if caps.hlg_to_sdr => (Range::Sdr, ToneMapSdr),
        _ => return Err(Error::NoConversion),
    };
    Ok(Plan {
        output,
        conversion,
        base_only,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum RouteState {
    Stale,
    Unknown,
    Saved,
    Waiting,
    Applied,
    Failed,
}
#[derive(Debug, PartialEq, Eq)]
pub struct RouteKey<'a> {
    pub session: &'a str,
    pub generation: u64,
    pub operation: &'a str,
    pub endpoint: &'a str,
}
pub struct Observation<'a> {
    pub key: RouteKey<'a>,
    pub saved: bool,
    pub playing: bool,
    pub failed: bool,
    pub graph_endpoint: Option<&'a str>,
    pub player_confirmed: Option<bool>,
}
pub fn route_state(expected: &RouteKey<'_>, observed: &Observation<'_>) -> RouteState {
    use RouteState::*;
    if expected != &observed.key {
        return Stale;
    }
    if observed.failed {
        return Failed;
    }
    if !observed.playing {
        return if observed.saved { Saved } else { Waiting };
    }
    match (observed.graph_endpoint, observed.player_confirmed) {
        (Some(id), Some(true)) if id == expected.endpoint => Applied,
        (None, _) | (_, None) => Unknown,
        _ => Waiting,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_paths() {
        for pq in [false, true] {
            let caps = Capabilities {
                pq,
                pq_to_sdr: true,
                ..Default::default()
            };
            assert_eq!(match_source(Source::Sdr, &caps).unwrap().output, Range::Sdr);
            let p = match_source(Source::Hdr10, &caps).unwrap();
            assert_eq!(p.output, if pq { Range::Pq } else { Range::Sdr });
            assert_eq!(
                p.conversion,
                if pq {
                    Conversion::Native
                } else {
                    Conversion::ToneMapSdr
                }
            );
        }
    }
    #[test]
    fn dynamic_metadata() {
        let mut c = Capabilities {
            pq: true,
            ..Default::default()
        };
        assert!(match_source(Source::Hdr10Plus, &c).unwrap().base_only);
        c.hdr10_plus = true;
        assert_eq!(
            match_source(Source::Hdr10Plus, &c).unwrap().output,
            Range::Hdr10Plus
        );
        assert_eq!(
            match_source(Source::DolbyVision { compatible: None }, &c),
            Err(Error::UnsupportedProfile)
        );
        assert!(
            match_source(
                Source::DolbyVision {
                    compatible: Some(Base::Hdr10)
                },
                &c
            )
            .unwrap()
            .base_only
        );
    }
    #[test]
    fn hlg_requires_real_conversion() {
        let mut c = Capabilities {
            pq: true,
            pq_to_sdr: true,
            ..Default::default()
        };
        assert_eq!(match_source(Source::Hlg, &c), Err(Error::NoConversion));
        c.hlg_to_pq = true;
        assert_eq!(
            match_source(Source::Hlg, &c).unwrap().conversion,
            Conversion::HlgToPq
        );
        c.hlg = true;
        assert_eq!(match_source(Source::Hlg, &c).unwrap().output, Range::Hlg);
        assert_eq!(
            match_source(Source::Unknown, &c),
            Err(Error::MissingMetadata)
        );
    }
    #[test]
    fn preference_is_not_a_route() {
        let key = || RouteKey {
            session: "a",
            generation: 3,
            operation: "1",
            endpoint: "headphones",
        };
        let mut o = Observation {
            key: key(),
            saved: true,
            playing: false,
            failed: false,
            graph_endpoint: None,
            player_confirmed: None,
        };
        assert_eq!(route_state(&key(), &o), RouteState::Saved);
        o.playing = true;
        assert_eq!(route_state(&key(), &o), RouteState::Unknown);
        o.graph_endpoint = Some("hdmi");
        o.player_confirmed = Some(true);
        assert_eq!(route_state(&key(), &o), RouteState::Waiting);
        o.graph_endpoint = Some("headphones");
        assert_eq!(route_state(&key(), &o), RouteState::Applied);
        o.key.generation += 1;
        assert_eq!(route_state(&key(), &o), RouteState::Stale);
    }
}

/// Frame rate in thousandths as reported by Kodi Player.Process(videofps).
/// Keep the rounded sample separate from exact stream timestamps.
pub fn measured_fps(label: &str) -> Option<f64> {
    label
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
}

/// Pick the smallest integral cadence from verified modes at the desired
/// resolution and dynamic range. 50 ppm allows metadata rounding while
/// keeping 24000/1001 distinct from 24 Hz.
pub fn cadence(fps: f64, modes: &[u32]) -> Option<u32> {
    if !fps.is_finite() || fps <= 0.0 {
        return None;
    }
    modes
        .iter()
        .copied()
        .filter(|&mhz| {
            let ratio = mhz as f64 / (fps * 1000.0);
            let n = ratio.round();
            n >= 1.0 && (ratio - n).abs() <= n * 0.00005
        })
        .min()
}
#[test]
fn fractional_refresh() {
    assert_eq!(measured_fps("0.000"), None);
    assert_eq!(measured_fps("NaN"), None);
    assert_eq!(cadence(23.976, &[24000, 60000, 119880]), Some(119880));
    assert_eq!(cadence(24.0, &[23976, 48000, 24000]), Some(24000));
    assert_eq!(cadence(25.0, &[59940, 60000]), None);
    assert_eq!(cadence(29.970, &[60000, 59940]), Some(59940));
}
