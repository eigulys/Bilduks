//! Dreist's app profile (`dreist_formats::profile`): the workspace's
//! reference profile with Dreist's own resources (this repository's
//! `assets/ui` and `assets/factory` in development builds).

use dreist_formats::profile::{BASE, Profile, Resources};

pub static DREIST: Profile = Profile {
    ui: Resources { dev_dirs: &[concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/ui")], ..BASE.ui },
    factory: Resources { dev_dirs: &[concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/factory")], ..BASE.factory },
    // The beta's settings folder.
    legacy_settings_dirs: &["Geist-rs"],
    ..BASE
};

/// Install Dreist's profile (before any window, document or settings use).
pub fn install() {
    dreist_formats::profile::install(&DREIST);
}

/// Plugin identity shown to the host. The `geist2-compat` build presents the
/// original instrument's name/vendor so FL Studio groups this VST3 with the
/// original's VST2 entry and loads it in the original's place. These are legacy
/// identity names; upstream centralizes such names in `dreist_formats::legacy`
/// (move them there once `commons` is forked).
#[cfg(feature = "geist2-compat")]
pub const PLUGIN_NAME: &str = "Geist2";
#[cfg(not(feature = "geist2-compat"))]
pub const PLUGIN_NAME: &str = "Dreist";

#[cfg(feature = "geist2-compat")]
pub const PLUGIN_VENDOR: &str = "FXpansion";
#[cfg(not(feature = "geist2-compat"))]
pub const PLUGIN_VENDOR: &str = "Dreist";

#[cfg(test)]
mod tests {
    #[test]
    fn dreist_finds_its_own_resources() {
        super::install();
        let p = dreist_formats::profile::get();
        assert_eq!((p.product, p.save.project), ("Dreist", "dreist"));
        assert!(dreist_formats::paths::ui_dir().join("Skin/HeaderBar.skin").is_file());
        assert!(dreist_formats::paths::resources_dir().join("Effects").is_dir());
    }
}
