use core::ffi::c_int;

use num_bigint::{BigInt, BigUint, Sign};

use super::resource::{Resource, argument_bytes, argument_integer, host_functions, push_bytes};
use crate::api::{self as lua, LuaState};
use crate::handle::Lua;
use crate::host::api::Outcome;

const MAX_BITS: u64 = 1 << 20;
const TOO_LARGE: &str = "bigint is too large";
const WITNESSES: [u32; 25] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97,
];
const BIGINT: Resource<BigInt> = Resource::new(c"astral:bigint", "bigint");

/// Reads decimal text, or `0x` and `0b` digits, with an optional leading minus.
pub fn parse(text: &[u8]) -> Result<BigInt, String> {
    let (negative, digits) = match text.strip_prefix(b"-") {
        Some(digits) => (true, digits),
        None => (false, text),
    };
    let (radix, digits) = match digits {
        [b'0', b'x' | b'X', rest @ ..] if !rest.is_empty() => (16, rest),
        [b'0', b'b' | b'B', rest @ ..] if !rest.is_empty() => (2, rest),
        _ => (10, digits),
    };

    if digits.len() as u64 * 4 > MAX_BITS {
        return Err(TOO_LARGE.to_owned());
    }

    let size = if digits.is_empty() {
        BigUint::ZERO
    } else {
        BigUint::parse_bytes(digits, radix)
            .ok_or_else(|| "bigint text holds a character that is not a digit".to_owned())?
    };

    Ok(BigInt::from_biguint(
        if negative { Sign::Minus } else { Sign::Plus },
        size,
    ))
}

/// Divides so the remainder is never negative. Dividing by zero gives the dividend back, as Pluto does.
pub fn divide(dividend: &BigInt, divisor: &BigInt) -> (BigInt, BigInt) {
    if divisor.sign() == Sign::NoSign {
        return (dividend.clone(), BigInt::ZERO);
    }

    let quotient = dividend / divisor;
    let remainder = dividend % divisor;

    if remainder.sign() != Sign::Minus {
        return (quotient, remainder);
    }

    if divisor.sign() == Sign::Minus {
        (quotient + 1, remainder - divisor)
    } else {
        (quotient - 1, remainder + divisor)
    }
}

pub fn power(base: &BigInt, exponent: &BigInt) -> Result<BigInt, String> {
    let exponent = u32::try_from(exponent.magnitude()).map_err(|_| TOO_LARGE.to_owned())?;

    if base.bits() > 1 && base.bits().saturating_mul(u64::from(exponent)) > MAX_BITS {
        return Err(TOO_LARGE.to_owned());
    }

    Ok(base.pow(exponent))
}

pub fn greatest_common_divisor(left: &BigInt, right: &BigInt) -> BigInt {
    let (mut left, mut right) = (left.magnitude().clone(), right.magnitude().clone());

    while right != BigUint::ZERO {
        let remainder = &left % &right;
        left = core::mem::replace(&mut right, remainder);
    }

    BigInt::from(left)
}

/// Miller-Rabin with the first primes as witnesses, so the same number always gives the same answer.
pub fn is_probable_prime(number: &BigInt, rounds: usize) -> bool {
    let number = number.magnitude();
    let one = BigUint::from(1u32);

    for prime in WITNESSES {
        let prime = BigUint::from(prime);
        if *number == prime {
            return true;
        }
        if number % &prime == BigUint::ZERO {
            return false;
        }
    }

    if *number <= one {
        return false;
    }

    let before = number - &one;
    let halvings = before.trailing_zeros().unwrap_or(0);
    let odd = &before >> halvings;

    WITNESSES
        .iter()
        .take(rounds.clamp(1, WITNESSES.len()))
        .all(|witness| {
            let mut power = BigUint::from(*witness).modpow(&odd, number);
            if power == one || power == before {
                return true;
            }
            for _ in 1..halvings {
                power = &power * &power % number;
                if power == before {
                    return true;
                }
            }
            false
        })
}

fn operand(lua: &Lua, index: c_int) -> Result<BigInt, String> {
    if lua.kind(index) == lua::TNUMBER {
        return Ok(BigInt::from(argument_integer(lua, index)?));
    }

    BIGINT.view(lua, index).cloned()
}

fn pair(lua: &Lua) -> Result<(BigInt, BigInt), String> {
    Ok((operand(lua, 1)?, operand(lua, 2)?))
}

fn give(lua: &mut Lua, value: BigInt) -> Outcome {
    if value.bits() > MAX_BITS {
        return Err(TOO_LARGE.to_owned());
    }

    BIGINT.push(lua, value);
    Ok(1)
}

fn new(lua: &mut Lua) -> Outcome {
    let value = if lua.kind(1) == lua::TNUMBER {
        operand(lua, 1)?
    } else {
        parse(argument_bytes(lua, 1)?)?
    };
    give(lua, value)
}

fn add(lua: &mut Lua) -> Outcome {
    let (left, right) = pair(lua)?;
    give(lua, left + right)
}

fn subtract(lua: &mut Lua) -> Outcome {
    let (left, right) = pair(lua)?;
    give(lua, left - right)
}

fn multiply(lua: &mut Lua) -> Outcome {
    let (left, right) = pair(lua)?;
    give(lua, left * right)
}

fn quotient(lua: &mut Lua) -> Outcome {
    let (left, right) = pair(lua)?;
    give(lua, divide(&left, &right).0)
}

fn quotient_and_remainder(lua: &mut Lua) -> Outcome {
    let (left, right) = pair(lua)?;
    let (quotient, remainder) = divide(&left, &right);
    give(lua, quotient)?;
    give(lua, remainder)?;
    Ok(2)
}

fn remainder(lua: &mut Lua) -> Outcome {
    let (left, right) = pair(lua)?;
    give(lua, divide(&left, &right).1)
}

fn raise_to(lua: &mut Lua) -> Outcome {
    let (left, right) = pair(lua)?;
    let result = power(&left, &right)?;
    give(lua, result)
}

fn negate(lua: &mut Lua) -> Outcome {
    let value = operand(lua, 1)?;
    give(lua, -value)
}

fn absolute(lua: &mut Lua) -> Outcome {
    let value = operand(lua, 1)?;
    give(lua, BigInt::from(value.into_parts().1))
}

fn common_divisor(lua: &mut Lua) -> Outcome {
    let (left, right) = pair(lua)?;
    give(lua, greatest_common_divisor(&left, &right))
}

fn compare(lua: &mut Lua, holds: fn(&BigInt, &BigInt) -> bool) -> Outcome {
    let (left, right) = pair(lua)?;
    lua.push_bool(holds(&left, &right));
    Ok(1)
}

fn equal(lua: &mut Lua) -> Outcome {
    compare(lua, |left, right| left == right)
}

fn less(lua: &mut Lua) -> Outcome {
    compare(lua, |left, right| left < right)
}

fn at_most(lua: &mut Lua) -> Outcome {
    compare(lua, |left, right| left <= right)
}

fn text(lua: &mut Lua) -> Outcome {
    let text = operand(lua, 1)?.to_string();
    push_bytes(lua, text.as_bytes())
}

fn hexadecimal(lua: &mut Lua) -> Outcome {
    let text = format!("{:X}", operand(lua, 1)?);
    push_bytes(lua, text.as_bytes())
}

fn binary(lua: &mut Lua) -> Outcome {
    let text = format!("{:b}", operand(lua, 1)?);
    push_bytes(lua, text.as_bytes())
}

fn bit_length(lua: &mut Lua) -> Outcome {
    let bits = operand(lua, 1)?.bits();
    lua.push_integer(i64::try_from(bits).unwrap_or(i64::MAX));
    Ok(1)
}

fn probable_prime(lua: &mut Lua) -> Outcome {
    let rounds = usize::try_from(argument_integer(lua, 2)?).unwrap_or(0);
    let prime = is_probable_prime(&operand(lua, 1)?, rounds);
    lua.push_bool(prime);
    Ok(1)
}

fn export(lua: &mut Lua) -> Outcome {
    let value = operand(lua, 1)?;
    let bytes = match value.sign() {
        Sign::NoSign => Vec::new(),
        _ => value.magnitude().to_bytes_be(),
    };
    let wanted = if lua.is_none_or_nil(2) {
        0
    } else {
        usize::try_from(argument_integer(lua, 2)?).unwrap_or(0)
    };

    if wanted as u64 > MAX_BITS {
        return Err(TOO_LARGE.to_owned());
    }

    let mut padded = vec![0; wanted.saturating_sub(bytes.len())];
    padded.extend(bytes);
    push_bytes(lua, &padded)
}

fn import(lua: &mut Lua) -> Outcome {
    let value = BigInt::from_bytes_be(Sign::Plus, argument_bytes(lua, 1)?);
    give(lua, value)
}

host_functions! {
    bigint_new => new;
    bigint_add => add;
    bigint_sub => subtract;
    bigint_mul => multiply;
    bigint_div => quotient_and_remainder;
    bigint_quotient => quotient;
    bigint_mod => remainder;
    bigint_pow => raise_to;
    bigint_unm => negate;
    bigint_abs => absolute;
    bigint_gcd => common_divisor;
    bigint_eq => equal;
    bigint_lt => less;
    bigint_le => at_most;
    bigint_tostring => text;
    bigint_hex => hexadecimal;
    bigint_binary => binary;
    bigint_bitlength => bit_length;
    bigint_isprobableprime => probable_prime;
    bigint_export => export;
    bigint_import => import;
}

/// Opens Pluto's `bigint` library for whole numbers of any size.
pub unsafe extern "C" fn open_bigint(state: *mut LuaState) -> c_int {
    BIGINT.open(
        &mut unsafe { Lua::from_raw(state) },
        &[
            (c"new", bigint_new),
            (c"add", bigint_add),
            (c"sub", bigint_sub),
            (c"mul", bigint_mul),
            (c"div", bigint_div),
            (c"mod", bigint_mod),
            (c"pow", bigint_pow),
            (c"tostring", bigint_tostring),
            (c"eq", bigint_eq),
            (c"lt", bigint_lt),
            (c"le", bigint_le),
            (c"hex", bigint_hex),
            (c"binary", bigint_binary),
            (c"bitlength", bigint_bitlength),
            (c"abs", bigint_abs),
            (c"gcd", bigint_gcd),
            (c"isprobableprime", bigint_isprobableprime),
            (c"export", bigint_export),
            (c"import", bigint_import),
        ],
        &[
            (c"__add", bigint_add),
            (c"__sub", bigint_sub),
            (c"__mul", bigint_mul),
            (c"__div", bigint_quotient),
            (c"__mod", bigint_mod),
            (c"__pow", bigint_pow),
            (c"__tostring", bigint_tostring),
            (c"__eq", bigint_eq),
            (c"__lt", bigint_lt),
            (c"__le", bigint_le),
            (c"__unm", bigint_unm),
        ],
    )
}
