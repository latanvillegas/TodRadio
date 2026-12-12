/// Numbers of stations by state, counted with one query
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct StationCounts {
    /// The last check was ok
    pub working: u64,
    /// The last check failed, or the station was never checked
    pub broken: u64,
    /// The stream sends the headers of its owner (`has_extended_info`)
    pub extended_info: u64,
}
