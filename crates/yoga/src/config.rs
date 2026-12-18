use crate::enums::{Errata, ExperimentalFeature};

#[derive(Clone, Debug)]
pub struct Config {
    use_web_defaults: bool,
    version: u32,
    experimental_features: u8,
    errata: Errata,
    point_scale_factor: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            use_web_defaults: false,
            version: 0,
            experimental_features: 0,
            errata: Errata::MIN_SIZE_UNDEFINED_INSTEAD_OF_AUTO
                .union(Errata::FLEX_FIRST_PASS_USES_RUNNING_TOTALS)
                .union(Errata::FIT_CONTENT_ROW_KEEPS_MAX_CONTENT_WIDTH)
                .union(Errata::FLEX_FROM_CLAMPED_FLEX_BASIS)
                .union(Errata::PERCENT_HEIGHT_AGAINST_INDEFINITE_OWNER)
                .union(Errata::CONTENT_SIZED_PERCENT_WIDTH_UNRESOLVED)
                .union(Errata::FLEX_ITEM_PERCENT_MIN_MAX_AGAINST_CONTAINER_OWNER)
                .union(Errata::FLEX_ASPECT_RATIO_USES_BORDER_BOX)
                .union(Errata::FLEX_ASPECT_RATIO_OVERRIDES_CROSS_SIZE)
                .union(Errata::FLEX_FACTOR_SUM_BELOW_ONE_IGNORED),
            point_scale_factor: 1.0,
        }
    }
}

impl Config {
    pub fn use_web_defaults(&self) -> bool {
        self.use_web_defaults
    }

    pub fn set_use_web_defaults(&mut self, value: bool) {
        self.use_web_defaults = value;
    }

    pub fn is_experimental_feature_enabled(&self, feature: ExperimentalFeature) -> bool {
        self.experimental_features & (1 << feature as u8) != 0
    }

    pub fn set_experimental_feature_enabled(
        &mut self,
        feature: ExperimentalFeature,
        enabled: bool,
    ) {
        if self.is_experimental_feature_enabled(feature) != enabled {
            self.experimental_features ^= 1 << feature as u8;
            self.version += 1;
        }
    }

    pub fn use_web_flex_basis(&self) -> bool {
        self.is_experimental_feature_enabled(ExperimentalFeature::WebFlexBasis)
    }

    pub fn errata(&self) -> Errata {
        self.errata
    }

    pub fn set_errata(&mut self, errata: Errata) {
        if self.errata != errata {
            self.errata = errata;
            self.version += 1;
        }
    }

    pub fn has_errata(&self, errata: Errata) -> bool {
        self.errata.intersects(errata)
    }

    pub fn point_scale_factor(&self) -> f32 {
        self.point_scale_factor
    }

    pub fn set_point_scale_factor(&mut self, factor: f32) {
        if self.point_scale_factor != factor {
            self.point_scale_factor = factor;
            self.version += 1;
        }
    }

    pub fn version(&self) -> u32 {
        self.version
    }
}
