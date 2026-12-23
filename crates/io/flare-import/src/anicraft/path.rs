//! The path data of an `.anicraft` shape: absolute `M L Q C Z` commands, as AniCraft writes them.
//! Quadratic curves become cubic ones, the only curve Flare draws, and every number must be finite.

/// The most commands one path may hold; a file cannot make a shape bigger than this.
pub const MAX_PATH_COMMANDS: usize = 200_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    Move([f64; 2]),
    Line([f64; 2]),
    Cubic([f64; 2], [f64; 2], [f64; 2]),
    Close,
}

/// Parses SVG path data with absolute commands only. A relative or unknown command is an error:
/// the shape it belongs to is then dropped, with a note, rather than drawn wrongly.
pub fn parse(data: &str) -> Result<Vec<Cmd>, String> {
    let mut tokens = Tokens::new(data);
    let mut out: Vec<Cmd> = Vec::new();
    let mut current = [0.0f64; 2];
    let mut start = [0.0f64; 2];
    let mut command: Option<char> = None;
    while let Some(next) = tokens.peek_command() {
        if let Some(c) = next {
            command = Some(c);
            tokens.bump();
        }
        let Some(c) = command else {
            return Err("path data does not start with a command".into());
        };
        if out.is_empty() && c != 'M' {
            return Err("path data must start with M".into());
        }
        match c {
            'M' => {
                let p = tokens.point()?;
                push(&mut out, Cmd::Move(p))?;
                current = p;
                start = p;
                // Further pairs after M are implicit L commands.
                command = Some('L');
            }
            'L' => {
                let p = tokens.point()?;
                push(&mut out, Cmd::Line(p))?;
                current = p;
            }
            'Q' => {
                let control = tokens.point()?;
                let end = tokens.point()?;
                let c1 = lerp_towards(current, control);
                let c2 = lerp_towards(end, control);
                push(&mut out, Cmd::Cubic(c1, c2, end))?;
                current = end;
            }
            'C' => {
                let a = tokens.point()?;
                let b = tokens.point()?;
                let end = tokens.point()?;
                push(&mut out, Cmd::Cubic(a, b, end))?;
                current = end;
            }
            'Z' => {
                push(&mut out, Cmd::Close)?;
                current = start;
                command = None;
            }
            other => {
                return Err(format!(
                    "path command {other} is not absolute M, L, Q, C or Z"
                ));
            }
        }
    }
    Ok(out)
}

/// The control point of a quadratic curve as the cubic's: two thirds of the way from `from`.
fn lerp_towards(from: [f64; 2], control: [f64; 2]) -> [f64; 2] {
    [
        from[0] + (control[0] - from[0]) * 2.0 / 3.0,
        from[1] + (control[1] - from[1]) * 2.0 / 3.0,
    ]
}

fn push(out: &mut Vec<Cmd>, cmd: Cmd) -> Result<(), String> {
    if out.len() >= MAX_PATH_COMMANDS {
        return Err(format!(
            "a path holds more than {MAX_PATH_COMMANDS} commands"
        ));
    }
    out.push(cmd);
    Ok(())
}

/// Applies `a` (`[a b c d e f]`, mapping `(x, y)` to `(a x + c y + e, b x + d y + f)`) to every point.
pub fn transform(cmds: &mut [Cmd], a: [f64; 6]) {
    let map = |p: [f64; 2]| {
        [
            a[0] * p[0] + a[2] * p[1] + a[4],
            a[1] * p[0] + a[3] * p[1] + a[5],
        ]
    };
    for cmd in cmds {
        *cmd = match *cmd {
            Cmd::Move(p) => Cmd::Move(map(p)),
            Cmd::Line(p) => Cmd::Line(map(p)),
            Cmd::Cubic(x, y, p) => Cmd::Cubic(map(x), map(y), map(p)),
            Cmd::Close => Cmd::Close,
        };
    }
}

struct Tokens<'a> {
    rest: &'a str,
}

impl<'a> Tokens<'a> {
    fn new(data: &'a str) -> Self {
        Tokens { rest: data }
    }

    fn skip_separators(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }

    fn has_more(&mut self) -> bool {
        self.skip_separators();
        !self.rest.is_empty()
    }

    /// `Some(Some(letter))` at a command, `Some(None)` at a number (the command repeats), `None`
    /// at the end.
    fn peek_command(&mut self) -> Option<Option<char>> {
        if !self.has_more() {
            return None;
        }
        let c = self.rest.chars().next()?;
        Some(c.is_ascii_alphabetic().then_some(c))
    }

    fn bump(&mut self) {
        if let Some(c) = self.rest.chars().next() {
            self.rest = &self.rest[c.len_utf8()..];
        }
    }

    fn number(&mut self) -> Result<f64, String> {
        self.skip_separators();
        let len = self
            .rest
            .char_indices()
            .take_while(|&(i, c)| {
                c.is_ascii_digit()
                    || c == '.'
                    || c == 'e'
                    || c == 'E'
                    || ((c == '-' || c == '+') && (i == 0 || self.rest[..i].ends_with(['e', 'E'])))
            })
            .map(|(i, c)| i + c.len_utf8())
            .last()
            .unwrap_or(0);
        let (text, tail) = self.rest.split_at(len);
        let value: f64 = text
            .parse()
            .map_err(|_| format!("{text:?} is not a number"))?;
        if !value.is_finite() {
            return Err("a path coordinate is not finite".into());
        }
        self.rest = tail;
        Ok(value)
    }

    fn point(&mut self) -> Result<[f64; 2], String> {
        Ok([self.number()?, self.number()?])
    }
}

#[cfg(test)]
#[path = "path_tests.rs"]
mod tests;
