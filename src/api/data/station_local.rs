use serde::{Deserialize, Serialize};

/// What a server counted itself for a station (`/{format}/stations/local`).
///
/// Every server offers its own numbers, fetches the numbers of the other
/// servers and adds them up. The sums are never offered, so nothing is
/// counted twice. A server does not copy the votes of another one.
#[derive(PartialEq, Eq, Serialize, Deserialize, Debug, Clone)]
pub struct StationLocal {
    pub stationuuid: String,
    /// Votes that the server took itself and that still count. No default:
    /// an answer without it is not this list.
    pub local_votes: u32,
}

impl StationLocal {
    pub fn new(stationuuid: String, local_votes: u32) -> Self {
        StationLocal {
            stationuuid,
            local_votes,
        }
    }

    /// Write one station as element of the xml list
    pub fn xml_write_local<W: std::io::Write>(
        xml: &mut xml_writer::XmlWriter<W>,
        entry: StationLocal,
    ) -> std::io::Result<()> {
        xml.begin_elem("station")?;
        xml.attr_esc("stationuuid", &entry.stationuuid)?;
        xml.attr_esc("local_votes", &entry.local_votes.to_string())?;
        xml.end_elem()?;
        Ok(())
    }
}
