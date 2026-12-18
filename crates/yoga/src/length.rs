use crate::numeric::{UNDEFINED, inexact_equals, is_infinite, is_undefined};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Length {
    #[default]
    Undefined,
    Auto,
    Points(f32),
    Percent(f32),
}

impl Length {
    pub fn points(value: f32) -> Self {
        if is_undefined(value) || is_infinite(value) {
            Self::Undefined
        } else {
            Self::Points(value)
        }
    }

    pub fn percent(value: f32) -> Self {
        if is_undefined(value) || is_infinite(value) {
            Self::Undefined
        } else {
            Self::Percent(value)
        }
    }

    pub fn is_auto(self) -> bool {
        self == Self::Auto
    }

    pub fn is_undefined(self) -> bool {
        self == Self::Undefined
    }

    pub fn is_defined(self) -> bool {
        !self.is_undefined()
    }

    pub fn is_percent(self) -> bool {
        matches!(self, Self::Percent(_))
    }

    pub fn is_points(self) -> bool {
        matches!(self, Self::Points(_))
    }

    pub fn resolve(self, reference: f32) -> f32 {
        match self {
            Self::Points(value) => value,
            Self::Percent(value) => value * reference * 0.01,
            _ => UNDEFINED,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum SizeLength {
    #[default]
    Undefined,
    Auto,
    Points(f32),
    Percent(f32),
    MaxContent,
    FitContent,
    Stretch,
}

impl SizeLength {
    pub fn points(value: f32) -> Self {
        if is_undefined(value) || is_infinite(value) {
            Self::Undefined
        } else {
            Self::Points(value)
        }
    }

    pub fn percent(value: f32) -> Self {
        if is_undefined(value) || is_infinite(value) {
            Self::Undefined
        } else {
            Self::Percent(value)
        }
    }

    pub fn is_auto(self) -> bool {
        self == Self::Auto
    }

    pub fn is_undefined(self) -> bool {
        self == Self::Undefined
    }

    pub fn is_defined(self) -> bool {
        !self.is_undefined()
    }

    pub fn is_percent(self) -> bool {
        matches!(self, Self::Percent(_))
    }

    pub fn is_points(self) -> bool {
        matches!(self, Self::Points(_))
    }

    pub fn is_max_content(self) -> bool {
        self == Self::MaxContent
    }

    pub fn is_fit_content(self) -> bool {
        self == Self::FitContent
    }

    pub fn is_stretch(self) -> bool {
        self == Self::Stretch
    }

    pub fn resolve(self, reference: f32) -> f32 {
        match self {
            Self::Points(value) => value,
            Self::Percent(value) => value * reference * 0.01,
            _ => UNDEFINED,
        }
    }

    pub fn inexact_equals(self, other: Self) -> bool {
        match (self, other) {
            (Self::Points(a), Self::Points(b)) | (Self::Percent(a), Self::Percent(b)) => {
                inexact_equals(a, b)
            }
            _ => std::mem::discriminant(&self) == std::mem::discriminant(&other),
        }
    }
}
