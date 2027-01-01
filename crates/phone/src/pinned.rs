//! Makes a pinned call again: loads a plugin, calls one of its functions with the arguments of a real call and tells
//! what each line held, on a phone nobody looks at.

use std::collections::BTreeMap;
use std::fmt::Write;

use astral_core::lua::host::{self, activity};
use astral_core::lua::live_values;
use astral_core::lua::pins::{self, Argument, PINNED, Returned, Target};
use serde::{Deserialize, Serialize};

use crate::hunt::restart;
use crate::plugin_test::RECORDER;
use crate::silence::{what_it_did, why_not_running};
use crate::walk::{Values, values_of};

const ERROR: &str = "error: ";

#[derive(Clone, Debug, Deserialize)]
pub struct Pinned {
    pub plugin: String,
    pub target: Target,
    pub arguments: Vec<Argument>,
    /// Whether to leave out private values, for a call others may see.
    pub is_shared: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Made {
    pub returned: Vec<Returned>,
    pub values: Vec<Values>,
    pub error: Option<String>,
    /// What the function could read besides its arguments this time.
    pub state: BTreeMap<String, String>,
    /// How often it called each function of astral.
    pub calls: BTreeMap<String, usize>,
    /// The Lua code another file reaches the function with, when one can.
    pub reached_by: Option<String>,
}

fn module_of(target: &Target) -> Option<&str> {
    target.chunk.split_once('/').map(|(_, module)| module)
}

fn required(module: &str) -> String {
    format!("require({module:?})")
}

fn way_to(plugin: &str, target: &Target) -> Option<String> {
    let whole = required(module_of(target)?);
    let last = target.name.rsplit(['.', ':']).next().unwrap_or_default();

    [format!("{whole}.{last}"), whole]
        .into_iter()
        .find(|code| host::eval(plugin, &format!("({code}) == {PINNED}")) == "true")
}

fn state(plugin: &str) -> Option<BTreeMap<String, String>> {
    let _held = host::lock();
    let mut lua = unsafe { &*host::find(plugin)? }.lua()?;

    pins::state_now(&mut lua)
}

fn problem_of(answer: &str) -> Option<String> {
    answer.strip_prefix(ERROR).map(str::to_owned)
}

fn call(pinned: &Pinned) -> Result<Made, String> {
    let plugin = pinned.plugin.as_str();
    restart(plugin);

    if let Some(problem) = why_not_running(plugin) {
        return Err(problem);
    }

    if let Some(module) = module_of(&pinned.target)
        && let Some(problem) = problem_of(&host::eval(plugin, &required(module)))
    {
        return Err(problem);
    }

    let Some(state) = state(plugin) else {
        return Err(format!(
            "The plugin did not make the function {} when it started",
            pinned.target.name
        ));
    };

    let arguments = pinned
        .arguments
        .iter()
        .map(|argument| {
            if pinned.is_shared {
                argument.shared.as_str()
            } else {
                argument.code.as_str()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let reached_by = way_to(plugin, &pinned.target);
    let seen = live_values::changed(u64::MAX)["revision"]
        .as_u64()
        .unwrap_or_default();
    activity::record(true);
    activity::clear();
    let answer = host::eval_code(plugin, &format!("{PINNED}({arguments})"));
    let error = problem_of(&answer);

    Ok(Made {
        returned: serde_json::from_str(&answer).unwrap_or_default(),
        values: values_of(&pinned.target.chunk, seen),
        calls: what_it_did(plugin).0,
        error,
        state,
        reached_by,
    })
}

/// Loads the plugin and calls only the pinned function, with the values of the pinned call.
pub fn make(pinned: &Pinned) -> Result<Made, String> {
    let _held = host::lock();
    let found =
        host::find(&pinned.plugin).ok_or_else(|| format!("{} is not installed", pinned.plugin))?;

    if unsafe { (*found).signed } {
        return Err(format!(
            "{} is a released copy; open its source first",
            pinned.plugin
        ));
    }

    pins::keep(Some(pinned.target.clone()));
    live_values::start(&pinned.plugin, &[]);
    let made = call(pinned);
    live_values::stop();
    pins::keep(None);

    made
}

const SAME: &str = r#"
local fn same(left, right)
	if type(left) != "table" or type(right) != "table" then
		return left == right or (left != left and right != right)
	end
	for key, value in pairs(left) do
		if not same(value, right[key]) then
			return false
		end
	end
	for key in pairs(right) do
		if left[key] == nil then
			return false
		end
	end
	return true
end
"#;

/// A test that makes the call again and expects what it gave back, made without private values.
pub fn write_test(pinned: &Pinned) -> Result<String, String> {
    let shared = Pinned {
        is_shared: true,
        ..pinned.clone()
    };

    let made = make(&shared)?;

    if let Some(error) = made.error {
        return Err(format!(
            "The call fails without its private values: {error}"
        ));
    }

    let way = made.reached_by.ok_or_else(|| {
        format!(
            "A test can't reach {}: only a function a file of the lib folder gives away can be tested",
            pinned.target.name
        )
    })?;
    let expected = made
        .returned
        .into_iter()
        .map(|returned| match returned {
            Returned {
                is_private: true, ..
            } => {
                Err("The call gives back something private, which a test must not keep".to_owned())
            }
            Returned {
                code: Some(code), ..
            } => Ok(code),
            Returned { problem, .. } => Err(format!(
                "The call gives back {}, which a test can't compare",
                problem.unwrap_or_default()
            )),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let arguments = shared
        .arguments
        .iter()
        .map(|argument| argument.shared.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let name = pinned.target.name.replace(['"', '\\'], "'");

    let mut text = String::from(
        "package.path = arg[1]:gsub(\"main%.lua$\", \"?.lua\") .. \";\" .. package.path\n",
    );
    text.push_str(RECORDER);
    text.push_str(SAME);
    let _ = write!(
        text,
        "\nlocal returned = table.pack({way}({arguments}))\nassert(returned.n == {}, \"{name} gives back {} values\")\n",
        expected.len(),
        expected.len()
    );

    for (index, value) in (1..).zip(&expected) {
        let _ = writeln!(
            text,
            "assert(same(returned[{index}], {value}), \"{name} gives back another value {index}\")"
        );
    }

    let _ = writeln!(text, "print(\"ok: {name}\")");

    Ok(text)
}
