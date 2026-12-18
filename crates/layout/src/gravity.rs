use crate::yoga;

pub struct Gravity {
    pub end: bool,
    pub bottom: bool,
    pub center_horizontal: bool,
    pub center_vertical: bool,
}

impl Gravity {
    pub fn parse(value: &str) -> Self {
        let mut gravity = Gravity {
            end: false,
            bottom: false,
            center_horizontal: false,
            center_vertical: false,
        };

        for token in value.split('|') {
            match token.trim() {
                "end" | "right" => gravity.end = true,
                "bottom" => gravity.bottom = true,
                "center" => {
                    gravity.center_horizontal = true;
                    gravity.center_vertical = true;
                }
                "center_horizontal" | "centerHorizontal" => gravity.center_horizontal = true,
                "center_vertical" | "centerVertical" => gravity.center_vertical = true,
                _ => {}
            }
        }

        gravity
    }

    pub fn horizontal(&self) -> yoga::Align {
        if self.end {
            yoga::ALIGN_END
        } else if self.center_horizontal {
            yoga::ALIGN_CENTER
        } else {
            yoga::ALIGN_START
        }
    }

    pub fn vertical(&self) -> yoga::Align {
        if self.bottom {
            yoga::ALIGN_END
        } else if self.center_vertical {
            yoga::ALIGN_CENTER
        } else {
            yoga::ALIGN_START
        }
    }

    pub fn vertical_justify(&self) -> yoga::Justify {
        if self.bottom {
            yoga::JUSTIFY_END
        } else if self.center_vertical {
            yoga::JUSTIFY_CENTER
        } else {
            yoga::JUSTIFY_START
        }
    }
}
