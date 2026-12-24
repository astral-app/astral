use core::ffi::c_int;

use num_bigint::{BigInt, BigUint, Sign};

use super::resource::Resource;
use crate::api::{self as lua, Outcome};
use crate::handle::Lua;

const MAX_BITS: u64 = 1 << 20;
const LIMB_BITS: usize = 64;
const LIMBS_PER_STEP: usize = 4;
const TOO_LARGE: &str = "bigint is too large";

const WITNESSES: [u32; 25] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97,
];

const BIGINT: Resource<BigInt> = Resource::new("astral:bigint", "bigint");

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
    if lua.kind(index) == lua::Type::Number {
        return Ok(BigInt::from(lua.check_integer(index)?));
    }

    Ok(BIGINT.at(lua, index)?.borrow().clone())
}

fn pair(lua: &Lua) -> Result<(BigInt, BigInt), String> {
    Ok((operand(lua, 1)?, operand(lua, 2)?))
}

fn limbs(value: &BigInt) -> usize {
    value.bits() as usize / LIMB_BITS + 1
}

/// What it takes to multiply numbers of these sizes. Long ones are split up, which is quicker than
/// multiplying every part with every other.
fn product_steps(left: usize, right: usize) -> usize {
    1 + left.max(right) * left.min(right).isqrt() / LIMBS_PER_STEP
}

fn square_steps(limbs: usize) -> usize {
    1 + limbs * limbs / LIMBS_PER_STEP
}

/// Both numbers, after paying for a division of one by the other.
fn divided(lua: &mut Lua) -> Result<(BigInt, BigInt), String> {
    let (left, right) = pair(lua)?;
    let (long, short) = (limbs(&left), limbs(&right));
    lua.charge(1 + long.saturating_sub(short).saturating_add(1) * short / LIMBS_PER_STEP)?;
    Ok((left, right))
}

/// The number to write out as decimal text or the like, after paying for it.
fn written(lua: &mut Lua, steps: fn(usize) -> usize) -> Result<BigInt, String> {
    let value = operand(lua, 1)?;
    lua.charge(steps(limbs(&value)))?;
    Ok(value)
}

fn give(lua: &mut Lua, value: BigInt) -> Outcome {
    if value.bits() > MAX_BITS {
        return Err(TOO_LARGE.to_owned());
    }

    lua.charge(limbs(&value) / LIMBS_PER_STEP)?;
    let bytes = value.bits() as usize / 8;
    BIGINT.push(lua, value, bytes)?;
    Ok(1)
}

fn new(lua: &mut Lua) -> Outcome {
    let value = if lua.kind(1) == lua::Type::Number {
        operand(lua, 1)?
    } else {
        let limbs = lua.check_bytes(1)?.len() * 4 / LIMB_BITS;
        lua.charge(square_steps(limbs))?;
        parse(lua.check_bytes(1)?)?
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
    lua.charge(product_steps(limbs(&left), limbs(&right)))?;
    give(lua, left * right)
}

fn quotient(lua: &mut Lua) -> Outcome {
    let (left, right) = divided(lua)?;
    give(lua, divide(&left, &right).0)
}

fn quotient_and_remainder(lua: &mut Lua) -> Outcome {
    let (left, right) = divided(lua)?;
    let (quotient, remainder) = divide(&left, &right);
    give(lua, quotient)?;
    give(lua, remainder)?;
    Ok(2)
}

fn remainder(lua: &mut Lua) -> Outcome {
    let (left, right) = divided(lua)?;
    give(lua, divide(&left, &right).1)
}

fn raise_to(lua: &mut Lua) -> Outcome {
    let (left, right) = pair(lua)?;
    let length = u64::try_from(right.magnitude())
        .map_or(u64::MAX, |exponent| exponent.saturating_mul(left.bits()))
        .min(MAX_BITS) as usize
        / LIMB_BITS;
    lua.charge(product_steps(length, length))?;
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
    let length = limbs(&left).max(limbs(&right));
    lua.charge(length.saturating_mul(LIMB_BITS) * (4 + length / LIMBS_PER_STEP))?;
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
    let text = written(lua, square_steps)?.to_string();
    super::give(lua, text.as_bytes())
}

fn hexadecimal(lua: &mut Lua) -> Outcome {
    let text = format!("{:X}", written(lua, |limbs| limbs * 8)?);
    super::give(lua, text.as_bytes())
}

fn binary(lua: &mut Lua) -> Outcome {
    let text = format!("{:b}", written(lua, |limbs| limbs * 16)?);
    super::give(lua, text.as_bytes())
}

fn bit_length(lua: &mut Lua) -> Outcome {
    let bits = operand(lua, 1)?.bits();
    lua.push_integer(i64::try_from(bits).unwrap_or(i64::MAX));
    Ok(1)
}

fn probable_prime(lua: &mut Lua) -> Outcome {
    let rounds = usize::try_from(lua.check_integer(2)?).unwrap_or(0);
    let number = operand(lua, 1)?;
    let length = limbs(&number);
    let one_round = (length * LIMB_BITS).saturating_mul(2 + length * length / LIMBS_PER_STEP);
    lua.charge(one_round.saturating_mul(rounds.clamp(1, WITNESSES.len())))?;
    let prime = is_probable_prime(&number, rounds);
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
        usize::try_from(lua.check_integer(2)?).unwrap_or(0)
    };

    if wanted as u64 > MAX_BITS {
        return Err(TOO_LARGE.to_owned());
    }

    let mut padded = vec![0; wanted.saturating_sub(bytes.len())];
    padded.extend(bytes);
    super::give(lua, &padded)
}

fn import(lua: &mut Lua) -> Outcome {
    let value = BigInt::from_bytes_be(Sign::Plus, super::paid_bytes(lua, 1, 1)?);
    give(lua, value)
}

/// Opens Pluto's `bigint` library for whole numbers of any size.
pub fn open_bigint(lua: &mut Lua) -> Outcome {
    BIGINT.open(
        lua,
        &[
            ("new", new),
            ("add", add),
            ("sub", subtract),
            ("mul", multiply),
            ("div", quotient_and_remainder),
            ("mod", remainder),
            ("pow", raise_to),
            ("tostring", text),
            ("eq", equal),
            ("lt", less),
            ("le", at_most),
            ("hex", hexadecimal),
            ("binary", binary),
            ("bitlength", bit_length),
            ("abs", absolute),
            ("gcd", common_divisor),
            ("isprobableprime", probable_prime),
            ("export", export),
            ("import", import),
        ],
        &[
            ("__add", add),
            ("__sub", subtract),
            ("__mul", multiply),
            ("__div", quotient),
            ("__mod", remainder),
            ("__pow", raise_to),
            ("__tostring", text),
            ("__eq", equal),
            ("__lt", less),
            ("__le", at_most),
            ("__unm", negate),
        ],
    )
}
