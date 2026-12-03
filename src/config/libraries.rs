use crate::state::LibrarySource;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct LibrariesConfig {
    pub mbmap: bool,
    pub sunspec: bool,
    pub solarman: bool,
    pub disclaimer_accepted: bool,
}

impl Default for LibrariesConfig {
    fn default() -> Self {
        Self {
            mbmap: true,
            sunspec: true,
            solarman: true,
            disclaimer_accepted: false,
        }
    }
}

impl LibrariesConfig {
    pub const fn enabled(&self, source: LibrarySource) -> bool {
        match source {
            LibrarySource::Mbmap => self.mbmap,
            LibrarySource::SunSpec => self.sunspec,
            LibrarySource::Solarman => self.solarman,
        }
    }

    pub const fn toggle(&mut self, source: LibrarySource) {
        match source {
            LibrarySource::Mbmap => self.mbmap = !self.mbmap,
            LibrarySource::SunSpec => self.sunspec = !self.sunspec,
            LibrarySource::Solarman => self.solarman = !self.solarman,
        }
    }

    pub fn sources(&self) -> Vec<LibrarySource> {
        LibrarySource::ALL
            .into_iter()
            .filter(|&source| self.enabled(source))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::LibrariesConfig;
    use crate::config::Config;
    use crate::state::LibrarySource;

    #[test]
    fn every_library_source_is_on_by_default_and_in_older_configs() {
        assert_eq!(LibrariesConfig::default().sources(), LibrarySource::ALL);
        let config: Config = serde_json::from_str(r#"{"name": "old"}"#).expect("config");
        assert_eq!(config.libraries, LibrariesConfig::default());
        let partial: Config =
            serde_json::from_str(r#"{"libraries": {"sunspec": false}}"#).expect("config");
        assert_eq!(
            partial.libraries.sources(),
            [LibrarySource::Mbmap, LibrarySource::Solarman]
        );
    }

    #[test]
    fn library_sources_toggle_one_at_a_time() {
        let mut libraries = LibrariesConfig::default();
        libraries.toggle(LibrarySource::Mbmap);
        assert!(!libraries.enabled(LibrarySource::Mbmap));
        assert!(libraries.enabled(LibrarySource::SunSpec));
        libraries.toggle(LibrarySource::Mbmap);
        assert_eq!(libraries, LibrariesConfig::default());
    }
}
