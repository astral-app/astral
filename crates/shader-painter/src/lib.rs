//! Paints a theme's shader without a graphics card, a point at a time, so a check gives the same answer everywhere.

mod math;
mod run;
mod value;

use astral_graphics::shader::{framed, inputs};
use naga::front::wgsl::parse_str;
use naga::{Function, Handle, Module};

use run::Runner;
use value::{Number, Value};

const PAINT: &str = "paint";

/// A shader that is ready to be painted with a theme's colours.
pub struct Painter {
    module: Module,
    paint: Handle<Function>,
    inputs: Vec<f32>,
}

impl Painter {
    pub fn new(source: &str, colors: &[u32]) -> Result<Painter, String> {
        let whole = framed(source)?;
        let module = parse_str(&whole).map_err(|error| error.message().to_owned())?;
        let paint = module
            .functions
            .iter()
            .find(|(_, function)| function.name.as_deref() == Some(PAINT))
            .map(|(handle, _)| handle)
            .ok_or("the shader has no paint function")?;

        Ok(Painter {
            module,
            paint,
            inputs: inputs(colors, 1.0, false),
        })
    }

    /// Paints `wide` by `high` points as they stand after `seconds`, each red, green and blue over black.
    pub fn picture(
        &self,
        seconds: f64,
        [wide, high]: [usize; 2],
        screen: [f32; 2],
    ) -> Result<Vec<u8>, String> {
        let mut inputs = self.inputs.clone();
        inputs[0] = seconds as f32;
        let mut runner = Runner::new(&self.module, &inputs)?;
        let mut picture = Vec::with_capacity(wide * high * 3);

        for point in 0..wide * high {
            let at = [
                ((point % wide) as f32 + 0.5) / wide as f32,
                ((point / wide) as f32 + 0.5) / high as f32,
            ];
            runner.begin();
            let painted = runner.call(
                self.paint,
                vec![
                    Value::floats(&at),
                    Value::floats(&screen),
                    Value::from(seconds as f32),
                ],
            )?;
            let painted: Result<Vec<f32>, String> = painted
                .numbers()?
                .iter()
                .map(|number: &Number| number.float())
                .collect();
            let painted = painted?;
            let shown = painted[3].clamp(0.0, 1.0);

            picture.extend(
                painted[..3]
                    .iter()
                    .map(|channel| (channel.clamp(0.0, 1.0) * shown * 255.0).round() as u8),
            );
        }

        Ok(picture)
    }
}
