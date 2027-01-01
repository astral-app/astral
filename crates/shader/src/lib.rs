#[cfg(all(target_family = "wasm", feature = "checker"))]
mod exports;

pub const COLORS: usize = 4;
pub const LONGEST: usize = 16 * 1024;

const CHAT_FUNCTIONS: [&str; 3] = ["chat_liveliness", "chat_quiet_seconds", "chat_typing"];
const LONGEST_QUIET_SECONDS: f32 = 3600.0;

/// A shader is not told about messages that follow faster, as one that lights up for each would flash too often.
pub const SHORTEST_QUIET_SECONDS: f64 = 0.4;

const BUSY_SECONDS: f64 = 10.0;

const FRAME: &str = "

struct AstralInputs { clock: vec4f, colors: array<vec4f, 4>, chat: vec4f }

@group(0) @binding(0) var<uniform> astral_inputs: AstralInputs;

fn theme_color(index: i32) -> vec3f {
    let count = max(i32(astral_inputs.clock.y), 1);
    return astral_inputs.colors[((index % count) + count) % count].rgb;
}

fn chat_liveliness() -> f32 { return astral_inputs.chat.x; }
fn chat_quiet_seconds() -> f32 { return astral_inputs.chat.y; }
fn chat_typing() -> f32 { return astral_inputs.chat.z; }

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
/// how fast it runs, the colours, then how lively the chat is, the seconds since its last message, how many
/// people type and whether the shader waits for messages.
pub fn inputs(colors: &[u32], speed: f64, wakes: bool) -> Vec<f32> {
    let used = colors.len().min(COLORS);
    let mut inputs = vec![0.0, used as f32, speed as f32, 0.0];

    for index in 0..COLORS {
        let color = colors.get(index).copied().unwrap_or_default();
        inputs.extend([16, 8, 0].map(|shift| ((color >> shift) & 0xFF) as f32 / 255.0));
        inputs.push(1.0);
    }

    inputs.extend([0.0, LONGEST_QUIET_SECONDS, 0.0, f32::from(u8::from(wakes))]);
    inputs
}

/// The numbers of a chat where a lot happens, for a check of a shader that reads them: it gets livelier and calms
/// down again, messages arrive as fast as a shader is told, and people start and stop typing.
pub fn busy_chat(seconds: f64) -> [f32; 3] {
    let lively = 1.0 - (seconds / BUSY_SECONDS % 2.0 - 1.0).abs();

    [
        lively as f32,
        (seconds % SHORTEST_QUIET_SECONDS) as f32,
        (seconds.floor() % 4.0) as f32,
    ]
}

/// Whether a theme's `paint` function reads anything about the chat.
pub fn reads_chat(paint: &str) -> bool {
    CHAT_FUNCTIONS.iter().any(|name| paint.contains(name))
}

/// A whole WGSL shader around a theme's `paint` function, whose lines keep their numbers.
pub fn framed(paint: &str) -> Result<String, String> {
    if paint.len() > LONGEST {
        return Err(format!("the shader is longer than {LONGEST} bytes"));
    }

    Ok(format!("{paint}{FRAME}"))
}

/// Why a phone would not draw a theme's `paint` function: it has to translate for Metal on iPhones, and for
/// OpenGL ES and Vulkan on Android. A problem on a line of its own starts with `line` and its number. The
/// function may come framed already.
#[cfg(any(
    all(target_family = "wasm", feature = "checker"),
    not(any(target_os = "android", target_os = "ios", target_family = "wasm"))
))]
pub fn problem(paint: &str) -> Option<String> {
    framed(paint.strip_suffix(FRAME).unwrap_or(paint))
        .and_then(|whole| {
            metal::translated(&whole)?;
            gl::translated(&whole)?;
            vulkan::translated(&whole)
        })
        .err()
}

/// The shader as this phone draws it: Metal on iPhones, OpenGL ES on Android, WGSL in the studio.
#[cfg(target_family = "wasm")]
pub fn compiled(paint: &str) -> Result<String, String> {
    framed(paint)
}

/// The shader as this phone keeps it: Metal on iPhones, WGSL on Android, whose drawing translates it for the
/// graphics library it found, and in the studio.
#[cfg(target_os = "android")]
pub fn compiled(paint: &str) -> Result<String, String> {
    let whole = framed(paint)?;
    checked::checked(&whole)?;

    Ok(whole)
}

/// The shader as this phone draws it: Metal on iPhones, OpenGL ES on Android, WGSL in the studio.
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn compiled(paint: &str) -> Result<String, String> {
    metal::translated(&framed(paint)?)
}

#[cfg(any(feature = "checker", not(target_family = "wasm")))]
mod checked {
    use naga::Module;
    use naga::SourceLocation;
    use naga::front::wgsl::parse_str;
    use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};

    use super::FRAME;

    pub fn checked(source: &str) -> Result<(Module, ModuleInfo), String> {
        let module = parse_str(source).map_err(|error| {
            let line = written_line(source, error.location(source));
            format!("{line}{}", error.message())
        })?;

        let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&module)
            .map_err(|error| {
                let line = written_line(source, error.location(source));
                format!("{line}{}", reasons(error.as_inner()))
            })?;

        Ok((module, info))
    }

    fn written_line(source: &str, place: Option<SourceLocation>) -> String {
        let written = source.strip_suffix(FRAME).unwrap_or(source).len();

        place
            .filter(|place| (place.offset as usize) < written)
            .map(|place| format!("line {}: ", place.line_number))
            .unwrap_or_default()
    }

    pub fn reasons(error: &dyn std::error::Error) -> String {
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

#[cfg(any(
    all(target_family = "wasm", feature = "checker"),
    not(any(target_os = "ios", target_family = "wasm"))
))]
pub mod gl {
    use naga::back::glsl::{Options, PipelineOptions, Version, Writer, WriterFlags};
    use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};
    use naga::{Module, ShaderStage, valid::ModuleInfo};

    use super::checked::{checked, reasons};

    const GLES: Version = Version::Embedded {
        version: 300,
        is_webgl: false,
    };

    fn stage(
        module: &Module,
        info: &ModuleInfo,
        stage: ShaderStage,
        entry: &str,
    ) -> Result<String, String> {
        let options = Options {
            version: GLES,
            writer_flags: WriterFlags::empty(),
            ..Options::default()
        };

        let pipeline = PipelineOptions {
            shader_stage: stage,
            entry_point: entry.to_owned(),
            multiview: None,
        };

        let policies = BoundsCheckPolicies {
            index: BoundsCheckPolicy::Restrict,
            buffer: BoundsCheckPolicy::Restrict,
            ..BoundsCheckPolicies::default()
        };

        let mut text = String::new();
        Writer::new(&mut text, module, info, &options, &pipeline, policies)
            .and_then(|mut writer| writer.write())
            .map_err(|error| reasons(&error))?;

        Ok(text)
    }

    /// The programs of a WGSL shader in OpenGL ES 3.0, for the corners and for the points between them.
    pub fn translated(source: &str) -> Result<(String, String), String> {
        let (module, info) = checked(source)?;
        let corners = stage(&module, &info, ShaderStage::Vertex, "vs_main")?;
        let points = stage(&module, &info, ShaderStage::Fragment, "fs_main")?;

        Ok((corners, points))
    }
}

#[cfg(any(
    all(target_family = "wasm", feature = "checker"),
    not(any(target_os = "ios", target_family = "wasm"))
))]
pub mod vulkan {
    use naga::back::spv::{Options, WriterFlags, write_vec};
    use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};

    use super::checked::{checked, reasons};

    /// A WGSL shader in SPIR-V for Vulkan, with both of its entry points.
    pub fn translated(source: &str) -> Result<Vec<u32>, String> {
        let (module, info) = checked(source)?;

        let options = Options {
            flags: WriterFlags::ADJUST_COORDINATE_SPACE,
            bounds_check_policies: BoundsCheckPolicies {
                index: BoundsCheckPolicy::Restrict,
                buffer: BoundsCheckPolicy::Restrict,
                ..BoundsCheckPolicies::default()
            },
            force_loop_bounding: true,
            ..Options::default()
        };

        write_vec(&module, &info, &options, None).map_err(|error| reasons(&error))
    }
}

#[cfg(any(
    all(target_family = "wasm", feature = "checker"),
    not(any(target_os = "android", target_family = "wasm"))
))]
mod metal {
    use naga::ResourceBinding;

    use naga::back::msl::{
        BindTarget, EntryPointResources, Options, PipelineOptions, write_string,
    };

    use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};

    use super::checked::{checked, reasons};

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
        let (module, info) = checked(source)?;

        write_string(&module, &info, &options(), &PipelineOptions::default())
            .map(|(metal, _)| metal)
            .map_err(|error| reasons(&error))
    }
}
