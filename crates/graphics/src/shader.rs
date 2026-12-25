pub const COLORS: usize = 4;
pub const LONGEST: usize = 16 * 1024;

const FRAME: &str = "

struct AstralInputs { clock: vec4f, colors: array<vec4f, 4> }

@group(0) @binding(0) var<uniform> astral_inputs: AstralInputs;

fn theme_color(index: i32) -> vec3f {
    let count = max(i32(astral_inputs.clock.y), 1);
    return astral_inputs.colors[((index % count) + count) % count].rgb;
}

struct AstralPoint { @builtin(position) position: vec4f, @location(0) at: vec2f }

@vertex fn vs_main(@builtin(vertex_index) index: u32) -> AstralPoint {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return AstralPoint(vec4f(corner * 2.0 - 1.0, 0.0, 1.0), vec2f(corner.x, 1.0 - corner.y));
}

@fragment fn fs_main(point: AstralPoint) -> @location(0) vec4f {
    let step = vec2f(abs(dpdx(point.at.x)), abs(dpdy(point.at.y)));
    let size = 1.0 / max(step, vec2f(0.00001));
    let painted = clamp(paint(point.at, size, astral_inputs.clock.x), vec4f(0.0), vec4f(1.0));
    return vec4f(painted.rgb * painted.a, painted.a);
}
";

/// The numbers a theme's shader reads: how many seconds it has run, how many colours the theme has,
/// how fast it runs, and the colours.
pub fn inputs(colors: &[u32], speed: f64) -> Vec<f32> {
    let used = colors.len().min(COLORS);
    let mut inputs = vec![0.0, used as f32, speed as f32, 0.0];

    for index in 0..COLORS {
        let color = colors.get(index).copied().unwrap_or_default();
        inputs.extend([16, 8, 0].map(|shift| ((color >> shift) & 0xFF) as f32 / 255.0));
        inputs.push(1.0);
    }

    inputs
}

/// A whole WGSL shader around a theme's `paint` function, whose lines keep their numbers.
pub fn framed(paint: &str) -> Result<String, String> {
    if paint.len() > LONGEST {
        return Err(format!("the shader is longer than {LONGEST} bytes"));
    }

    Ok(format!("{paint}{FRAME}"))
}

/// The shader as this phone draws it: Metal on iPhones, WGSL in the studio.
#[cfg(target_family = "wasm")]
pub fn compiled(paint: &str) -> Result<String, String> {
    framed(paint)
}

/// The shader as this phone draws it: Metal on iPhones, WGSL in the studio.
#[cfg(target_os = "android")]
pub fn compiled(_paint: &str) -> Result<String, String> {
    Err("Discord has no shader view on Android".to_owned())
}

/// The shader as this phone draws it: Metal on iPhones, WGSL in the studio.
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn compiled(paint: &str) -> Result<String, String> {
    metal::translated(&framed(paint)?)
}

#[cfg(not(any(target_os = "android", target_family = "wasm")))]
mod metal {
    use naga::ResourceBinding;
    use naga::back::msl::{
        BindTarget, EntryPointResources, Options, PipelineOptions, write_string,
    };
    use naga::front::wgsl::parse_str;
    use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};
    use naga::valid::{Capabilities, ValidationFlags, Validator};

    const METAL_VERSION: (u8, u8) = (2, 4);

    fn options() -> Options {
        let inputs = ResourceBinding {
            group: 0,
            binding: 0,
        };
        let slot = BindTarget {
            buffer: Some(0),
            ..BindTarget::default()
        };
        let resources = EntryPointResources {
            resources: std::iter::once((inputs, slot)).collect(),
            ..EntryPointResources::default()
        };

        Options {
            lang_version: METAL_VERSION,
            per_entry_point_map: ["vs_main", "fs_main"]
                .map(|name| (name.to_owned(), resources.clone()))
                .into_iter()
                .collect(),
            fake_missing_bindings: false,
            bounds_check_policies: BoundsCheckPolicies {
                index: BoundsCheckPolicy::Restrict,
                buffer: BoundsCheckPolicy::Restrict,
                ..BoundsCheckPolicies::default()
            },
            force_loop_bounding: true,
            ..Options::default()
        }
    }

    pub fn translated(source: &str) -> Result<String, String> {
        let module = parse_str(source).map_err(|error| {
            let line = error
                .location(source)
                .map(|place| format!("line {}: ", place.line_number))
                .unwrap_or_default();

            format!("{line}{}", error.message())
        })?;

        let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&module)
            .map_err(|error| reasons(error.as_inner()))?;

        write_string(&module, &info, &options(), &PipelineOptions::default())
            .map(|(metal, _)| metal)
            .map_err(|error| reasons(&error))
    }

    fn reasons(error: &dyn std::error::Error) -> String {
        let mut text = error.to_string();
        let mut cause = error.source();

        while let Some(inner) = cause {
            text.push_str(": ");
            text.push_str(&inner.to_string());
            cause = inner.source();
        }

        text
    }
}
