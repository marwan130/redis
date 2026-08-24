// more on resp specs: https://redis.io/docs/latest/develop/reference/protocol-spec/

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
    BigNumber(String),
    BulkError(Option<Vec<u8>>),
    VerbatimString {
        format: String,
        data: Vec<u8>,
    },
    Map(Vec<(Resp, Resp)>),
    Attributes {
        attribs: Vec<(Resp, Resp)>,
        value: Box<Resp>,
    },
    Set(Vec<Resp>),
    Push(Vec<Resp>),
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
            b'(' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?.to_string();
                Some(Resp::BigNumber(s))
            }
            b'!' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?;
                let len: isize = s.parse().ok()?;
                if len == -1 {
                    Some(Resp::BulkError(None))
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
                    Some(Resp::BulkError(Some(data.to_vec())))
                } else {
                    None
                }
            }
            b'=' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?;
                let len: isize = s.parse().ok()?;
                if len >= 0 {
                    let len = len as usize;
                    if self.pos + len + 2 > self.input.len() {
                        return None;
                    }
                    let full_data = &self.input[self.pos..self.pos + len];
                    self.pos += len;
                    if self.input[self.pos] == b'\r' && self.input[self.pos + 1] == b'\n' {
                        self.pos += 2;
                    } else {
                        return None;
                    }
                    if full_data.len() >= 4 && full_data[3] == b':' {
                        let format = std::str::from_utf8(&full_data[..3]).ok()?.to_string();
                        let data = full_data[4..].to_vec();
                        Some(Resp::VerbatimString { format, data })
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            b'%' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?;
                let len: isize = s.parse().ok()?;
                if len >= 0 {
                    let len = len as usize;
                    let mut entries = Vec::with_capacity(len);
                    for _ in 0..len {
                        let key = self.parse()?;
                        let val = self.parse()?;
                        entries.push((key, val));
                    }
                    Some(Resp::Map(entries))
                } else {
                    None
                }
            }
            b'|' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?;
                let len: isize = s.parse().ok()?;
                if len >= 0 {
                    let len = len as usize;
                    let mut attribs = Vec::with_capacity(len);
                    for _ in 0..len {
                        let key = self.parse()?;
                        let val = self.parse()?;
                        attribs.push((key, val));
                    }
                    let value = Box::new(self.parse()?);
                    Some(Resp::Attributes { attribs, value })
                } else {
                    None
                }
            }
            b'~' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?;
                let len: isize = s.parse().ok()?;
                if len >= 0 {
                    let len = len as usize;
                    let mut arr = Vec::with_capacity(len);
                    for _ in 0..len {
                        let item = self.parse()?;
                        arr.push(item);
                    }
                    Some(Resp::Set(arr))
                } else {
                    None
                }
            }
            b'>' => {
                let line = self.read_line()?;
                let s = std::str::from_utf8(line).ok()?;
                let len: isize = s.parse().ok()?;
                if len >= 0 {
                    let len = len as usize;
                    let mut arr = Vec::with_capacity(len);
                    for _ in 0..len {
                        let item = self.parse()?;
                        arr.push(item);
                    }
                    Some(Resp::Push(arr))
                } else {
                    None
                }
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

fn extract_string(item: Resp) -> Option<String> {
    match item {
        Resp::BulkString(Some(bytes)) => String::from_utf8(bytes).ok(),
        Resp::SimpleString(s) => Some(s),
        Resp::BigNumber(s) => Some(s),
        Resp::BulkError(Some(bytes)) => String::from_utf8(bytes).ok(),
        Resp::VerbatimString { data, .. } => String::from_utf8(data).ok(),
        Resp::Attributes { value, .. } => extract_string(*value),
        _ => None,
    }
}

fn extract_array(item: Resp) -> Option<Vec<Resp>> {
    match item {
        Resp::Array(Some(arr)) => Some(arr),
        Resp::Set(arr) => Some(arr),
        Resp::Push(arr) => Some(arr),
        Resp::Attributes { value, .. } => extract_array(*value),
        _ => None,
    }
}

pub fn parse_to_args(buf: &[u8]) -> Option<Vec<String>> {
    let mut parser = RespParser::new(buf);
    let resp = parser.parse()?;
    if let Some(arr) = extract_array(resp.clone()) {
        let mut args = Vec::new();
        for item in arr {
            args.push(extract_string(item)?);
        }
        Some(args)
    } else {
        extract_string(resp).map(|s| vec![s])
    }
}
