#[derive(Debug, Clone, PartialEq)]
pub enum Resp {
    SimpleString(String),
    Error(String),
    Integer(i64),
    BulkString(Option<Vec<u8>>),
    Array(Option<Vec<Resp>>),
    Null,
    Boolean(bool),
    Double(f64),
}

pub struct RespParser<'a> {
    input: &'a [u8],
    pos: usize,
}

impl<'a> RespParser<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        Self { input, pos: 0 }
    }

    fn read_line(&mut self) -> Option<&'a [u8]> {
        let start = self.pos;
        while self.pos + 1 < self.input.len() {
            if self.input[self.pos] == b'\r' && self.input[self.pos + 1] == b'\n' {
                let line = &self.input[start..self.pos];
                self.pos += 2;
                return Some(line);
            }
            self.pos += 1;
        }
        None
    }

    pub fn parse(&mut self) -> Option<Resp> {
        if self.pos >= self.input.len() {
            return None;
        }
        let prefix = self.input[self.pos];
        self.pos += 1;
        match prefix {
            b'+' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?.to_string();
                Some(Resp::SimpleString(s))
            }
            b'-' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?.to_string();
                Some(Resp::Error(s))
            }
            b':' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?;
                let val: i64 = s.parse().ok()?;
                Some(Resp::Integer(val))
            }
            b'$' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?;
                let len: isize = s.parse().ok()?;
                if len == -1 {
                    Some(Resp::BulkString(None))
                } else if len >= 0 {
                    let len = len as usize;
                    if self.pos + len + 2 > self.input.len() {
                        return None;
                    }
                    let data = &self.input[self.pos..self.pos + len];
                    self.pos += len;
                    if self.input[self.pos] == b'\r' && self.input[self.pos + 1] == b'\n' {
                        self.pos += 2;
                    } else {
                        return None;
                    }
                    Some(Resp::BulkString(Some(data.to_vec())))
                } else {
                    None
                }
            }
            b'*' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?;
                let len: isize = s.parse().ok()?;
                if len == -1 {
                    Some(Resp::Array(None))
                } else if len >= 0 {
                    let len = len as usize;
                    let mut arr = Vec::with_capacity(len);
                    for _ in 0..len {
                        let item = self.parse()?;
                        arr.push(item);
                    }
                    Some(Resp::Array(Some(arr)))
                } else {
                    None
                }
            }
            b'_' => {
                let _line = self.read_line()?;
                Some(Resp::Null)
            }
            b'#' => {
                let line = self.read_line()?;
                if line == b"t" {
                    Some(Resp::Boolean(true))
                } else if line == b"f" {
                    Some(Resp::Boolean(false))
                } else {
                    None
                }
            }
            b',' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?;
                let val: f64 = s.parse().ok()?;
                Some(Resp::Double(val))
            }
            _ => {
                self.pos -= 1;
                let line = self.read_line()?;
                let trimmed = std::str::from_utf8(line).ok()?;
                let parts: Vec<String> =
                    trimmed.split_whitespace().map(|s| s.to_string()).collect();
                if parts.is_empty() {
                    None
                } else {
                    let array = parts
                        .into_iter()
                        .map(|p| Resp::BulkString(Some(p.into_bytes())))
                        .collect();
                    Some(Resp::Array(Some(array)))
                }
            }
        }
    }
}

pub fn parse_to_args(buf: &[u8]) -> Option<Vec<String>> {
    let mut parser = RespParser::new(buf);
    let resp = parser.parse()?;
    match resp {
        Resp::Array(Some(arr)) => {
            let mut args = Vec::new();
            for item in arr {
                match item {
                    Resp::BulkString(Some(bytes)) => {
                        args.push(String::from_utf8(bytes).ok()?);
                    }
                    Resp::SimpleString(s) => {
                        args.push(s);
                    }
                    _ => return None,
                }
            }
            Some(args)
        }
        Resp::BulkString(Some(bytes)) => Some(vec![String::from_utf8(bytes).ok()?]),
        Resp::SimpleString(s) => Some(vec![s]),
        _ => None,
    }
}
