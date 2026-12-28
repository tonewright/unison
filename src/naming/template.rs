//! Compile literal name/side substitutions and up to two decimal slots.
//! Runtime parsing never scans the template or interprets a user expression.
use super::ProfileError;

const MAX_INDEX_DIGITS: usize = u32::MAX.ilog10() as usize + 1;

#[derive(Clone, Debug)]
pub(super) struct Spelling {
    pub before: String,
    pub after: String,
    pub width: usize,
    pub offset: i32,
}

#[derive(Debug, Clone)]
pub(super) struct LocalPattern {
    pub before: String,
    pub between: String,
    pub after: String,
    widths: [usize; 2],
    joint_first: bool,
}

struct Slot {
    prefix: String,
    chain: bool,
    width: usize,
}

// Keep the grammar identical for ordinary segments and both local numbers.
// Static digits next to a slot would make the inverse ambiguous.
fn parts(text: &str, name: &str, side: Option<&str>) -> Result<(Vec<Slot>, String), ProfileError> {
    let error = || ProfileError::Pattern(text.into());
    let mut rest = text;
    let mut out = String::new();
    let mut stem = Some(name);
    let mut marker = side;
    let mut slots = Vec::new();
    let digit = |c: char| c.is_ascii_digit();
    while let Some((literal, tail)) = rest.split_once('{') {
        if literal.contains('}') {
            return Err(error());
        }
        out.push_str(literal);
        let (key, next) = tail.split_once('}').ok_or_else(error)?;
        match key {
            "name" => out.push_str(stem.take().ok_or_else(error)?),
            "side" => out.push_str(marker.take().ok_or_else(error)?),
            _ => {
                let (key, width) = match key.split_once(":0") {
                    None => (key, 1),
                    Some((key, digits)) => {
                        let width = digits.parse::<usize>().map_err(|_| error())?;
                        if !(1..=MAX_INDEX_DIGITS).contains(&width) || digits != width.to_string() {
                            return Err(error());
                        }
                        (key, width)
                    }
                };
                if !matches!(key, "index" | "chain")
                    || slots.len() == 2
                    || out.ends_with(digit)
                    || !slots.is_empty() && (out.is_empty() || out.starts_with(digit))
                {
                    return Err(error());
                }
                slots.push(Slot {
                    prefix: std::mem::take(&mut out),
                    chain: key == "chain",
                    width,
                });
            }
        }
        rest = next;
    }
    out.push_str(rest);
    if text.chars().any(char::is_control)
        || rest.contains('}')
        || stem.is_some()
        || marker.is_some()
        || !slots.is_empty() && out.starts_with(digit)
    {
        return Err(error());
    }
    Ok((slots, out))
}

pub(super) fn pattern(
    text: &str,
    name: &str,
    side: Option<&str>,
    numbered: bool,
    offset: i32,
) -> Result<Spelling, ProfileError> {
    let (mut slots, tail) = parts(text, name, side)?;
    match (numbered, slots.pop()) {
        (false, None) => Ok(Spelling {
            before: tail,
            after: String::new(),
            width: 1,
            offset,
        }),
        (true, Some(slot)) if slots.is_empty() && !slot.chain => Ok(Spelling {
            before: slot.prefix,
            after: tail,
            width: slot.width,
            offset,
        }),
        _ => Err(ProfileError::Pattern(text.into())),
    }
}

/// Read the entire digit run, including any leading zeroes.
pub(super) fn number(text: &str) -> Option<(u32, &str)> {
    let mut value = 0u32;
    let mut len = 0;
    for byte in text.bytes().take_while(u8::is_ascii_digit) {
        if len == MAX_INDEX_DIGITS {
            return None;
        }
        value = value.checked_mul(10)?.checked_add(u32::from(byte - b'0'))?;
        len += 1;
    }
    (len > 0).then(|| (value, &text[len..]))
}

pub(super) fn padded(text: &str, tail: &str, width: usize) -> bool {
    let len = text.len() - tail.len();
    len == width || len > width && !text.starts_with('0')
}

impl LocalPattern {
    pub fn new(text: &str, name: &str, side: Option<&str>) -> Result<Self, ProfileError> {
        let (slots, after) = parts(text, name, side)?;
        let [first, second]: [Slot; 2] = slots
            .try_into()
            .map_err(|_| ProfileError::Pattern(text.into()))?;
        if first.chain == second.chain {
            return Err(ProfileError::Pattern(text.into()));
        }
        Ok(Self {
            before: first.prefix,
            between: second.prefix,
            after,
            widths: [first.width, second.width],
            joint_first: !first.chain,
        })
    }

    pub fn read(&self, text: &str, first: u32, tail: &str) -> Option<(u32, u32)> {
        if first == 0 || !padded(text, tail, self.widths[0]) {
            return None;
        }
        let remaining = tail.strip_prefix(&self.between)?;
        let (second, end) = number(remaining)?;
        if second == 0 || end != self.after || !padded(remaining, end, self.widths[1]) {
            return None;
        }
        Some(if self.joint_first {
            (second, first)
        } else {
            (first, second)
        })
    }

    pub fn render(&self, chain: u32, joint: u32) -> String {
        let (a, b) = if self.joint_first {
            (joint, chain)
        } else {
            (chain, joint)
        };
        let [w, v] = self.widths;
        format!(
            "{}{a:0w$}{}{b:0v$}{}",
            self.before, self.between, self.after
        )
    }
}
