//! Portable workflow grammar and cooperative interpreter.
pub(super) const TEXT_LIMIT: usize = 32768;
pub(super) const OP_LIMIT: usize = 512;
pub(super) const DEPTH: usize = 16;
pub(super) const IMAGE_SIDE: i32 = 24;
pub(super) const SEARCH_SIDE: i32 = 192;
const STEP_LIMIT: u32 = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Span(pub u16, pub u16);
impl Span {
    pub fn units(self, source: &[u16]) -> &[u16] {
        &source[self.0 as usize..self.1 as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Search {
    pub id: u8,
    pub area: Area,
    pub tolerance: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Condition {
    Eq(u8, i32),
    Pixel(i32, i32, u32, u8),
    Image(Search),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Op {
    Delay(u32),
    Target(Span),
    Move(i32, i32),
    Click(i32, i32, u8),
    Wheel(i32, i32, i32),
    Key(u8),
    Type(Span),
    Macro(Span),
    Image(Search, u32, bool),
    Set(u8, i32, bool),
    If(Condition, u16),
    Jump(u16),
    Loop(u16),
    Again(u16),
    Call(u16),
    Return,
}

#[derive(Clone, Copy)]
pub(super) struct Instruction {
    pub op: Op,
    pub line: u16,
}
const EMPTY: Instruction = Instruction {
    op: Op::Delay(0),
    line: 0,
};

#[derive(Clone, Copy)]
pub(super) struct Reference {
    pub w: i32,
    pub h: i32,
    pub rgb: Span,
}

pub(super) struct Program {
    pub code: [Instruction; OP_LIMIT],
    pub len: usize,
    pub refs: [Option<Reference>; 8],
}
impl Program {
    #[cfg(test)]
    pub const fn new() -> Self {
        Self {
            code: [EMPTY; OP_LIMIT],
            len: 0,
            refs: [None; 8],
        }
    }
    // Initialize on the heap in the Win32 host to avoid a large stack frame.
    pub unsafe fn initialize(ptr: *mut Self) {
        let code = core::ptr::addr_of_mut!((*ptr).code).cast::<Instruction>();
        for i in 0..OP_LIMIT {
            code.add(i).write(EMPTY);
        }
        core::ptr::addr_of_mut!((*ptr).len).write(0);
        core::ptr::addr_of_mut!((*ptr).refs).write([None; 8]);
    }
}

fn is_space(c: u16) -> bool {
    matches!(c, 9 | 13 | 32)
}
pub(super) fn equals(units: &[u16], ascii: &[u8]) -> bool {
    units.len() == ascii.len() && units.iter().zip(ascii).all(|(&a, &b)| a == b as u16)
}
pub(super) fn hex(c: u16) -> Option<u32> {
    match c {
        48..=57 => Some((c - 48) as u32),
        65..=70 => Some((c - 55) as u32),
        97..=102 => Some((c - 87) as u32),
        _ => None,
    }
}
pub(super) fn rgb(units: &[u16]) -> Option<u32> {
    if units.len() != 6 {
        return None;
    }
    units.iter().try_fold(0, |n, c| Some((n << 4) | hex(*c)?))
}

struct Words<'a> {
    source: &'a [u16],
    i: usize,
}
impl Words<'_> {
    fn skip(&mut self) {
        while self.source.get(self.i).is_some_and(|&c| is_space(c)) {
            self.i += 1;
        }
    }
    fn word(&mut self) -> Option<Span> {
        self.skip();
        let start = self.i;
        while self.source.get(self.i).is_some_and(|&c| !is_space(c)) {
            self.i += 1;
        }
        (self.i > start).then_some(Span(start as u16, self.i as u16))
    }
    fn rest(&mut self) -> Option<Span> {
        self.skip();
        let start = self.i;
        self.i = self.source.len();
        let units = &self.source[start..];
        // Quoting preserves leading/trailing whitespace in literal text.
        if units.len() > 2
            && units.first() == Some(&34)
            && units.last() == Some(&34)
            && !units[1..units.len() - 1].contains(&34)
            && char::decode_utf16(units[1..units.len() - 1].iter().copied()).all(|c| c.is_ok())
        {
            Some(Span(start as u16 + 1, self.i as u16 - 1))
        } else {
            None
        }
    }
    fn number(&mut self, min: i32, max: i32) -> Option<i32> {
        let s = self.word()?.units(self.source);
        let (negative, digits) = if s.first() == Some(&45) {
            (true, &s[1..])
        } else {
            (false, s)
        };
        if digits.is_empty() {
            return None;
        }
        let mut n = 0i32;
        for &d in digits {
            if !(48..=57).contains(&d) {
                return None;
            }
            n = n.checked_mul(10)?.checked_add((d - 48) as i32)?;
        }
        if negative {
            n = -n;
        }
        (min..=max).contains(&n).then_some(n)
    }
    fn xy(&mut self) -> Option<(i32, i32)> {
        Some((self.number(-65535, 65535)?, self.number(-65535, 65535)?))
    }
    fn search(&mut self) -> Option<Search> {
        let id = self.number(0, 7)? as u8;
        let (x, y) = self.xy()?;
        let w = self.number(1, SEARCH_SIDE)?;
        let h = self.number(1, SEARCH_SIDE)?;
        Some(Search {
            id,
            area: Area { x, y, w, h },
            tolerance: self.number(0, 32)? as u8,
        })
    }
}

#[derive(Clone, Copy)]
enum Block {
    None,
    If(usize),
    Else(usize),
    Loop(usize),
    Routine(usize),
}

pub(super) fn compile(source: &[u16], p: &mut Program) -> Result<(), u16> {
    if source.len() > TEXT_LIMIT || source.contains(&0) {
        return Err(1);
    }
    p.len = 0;
    p.refs = [None; 8];
    let mut routines = [None; 16];
    let mut blocks = [Block::None; DEPTH];
    let mut depth = 0usize;
    let mut offset = 0usize;
    let mut last_line = 1;
    for (row, raw) in source.split(|&c| c == 10).enumerate() {
        let line = (row + 1) as u16;
        last_line = line;
        let start = offset;
        offset += raw.len() + 1;
        let end = start + raw.iter().rposition(|c| !is_space(*c)).map_or(0, |i| i + 1);
        let mut w = Words {
            source: &source[..end],
            i: start,
        };
        let Some(name) = w.word() else {
            continue;
        };
        let word = name.units(source);
        if word[0] == 35 {
            continue;
        }
        let i = p.len;
        if i == OP_LIMIT {
            return Err(line);
        }
        let mut parse = || -> Option<Option<Op>> {
            let instruction = if equals(word, b"if") {
                let condition = w.word()?.units(source);
                let c = if equals(condition, b"var") {
                    Condition::Eq(w.number(0, 15)? as u8, w.number(-1_000_000, 1_000_000)?)
                } else if equals(condition, b"pixel") {
                    let (x, y) = w.xy()?;
                    Condition::Pixel(x, y, rgb(w.word()?.units(source))?, w.number(0, 32)? as u8)
                } else if equals(condition, b"image") {
                    Condition::Image(w.search()?)
                } else {
                    return None;
                };
                *blocks.get_mut(depth)? = Block::If(i);
                depth += 1;
                Op::If(c, 0)
            } else if equals(word, b"else") {
                let Block::If(open) = blocks[depth.checked_sub(1)?] else {
                    return None;
                };
                let Op::If(c, _) = p.code[open].op else {
                    return None;
                };
                p.code[open].op = Op::If(c, i as u16 + 1);
                blocks[depth - 1] = Block::Else(i);
                Op::Jump(0)
            } else if equals(word, b"loop") {
                let n = w.number(1, 1000)? as u16;
                *blocks.get_mut(depth)? = Block::Loop(i);
                depth += 1;
                Op::Loop(n)
            } else if equals(word, b"routine") {
                let id = w.number(0, 15)? as usize;
                if depth != 0 || routines[id].is_some() {
                    return None;
                }
                routines[id] = Some(i as u16 + 1);
                blocks[0] = Block::Routine(i);
                depth = 1;
                Op::Jump(0)
            } else if equals(word, b"end") {
                depth = depth.checked_sub(1)?;
                match blocks[depth] {
                    Block::If(open) => {
                        let Op::If(c, _) = p.code[open].op else {
                            return None;
                        };
                        p.code[open].op = Op::If(c, i as u16);
                        return w.word().is_none().then_some(None);
                    }
                    Block::Else(open) => {
                        p.code[open].op = Op::Jump(i as u16);
                        return w.word().is_none().then_some(None);
                    }
                    Block::Loop(open) => Op::Again(open as u16 + 1),
                    Block::Routine(open) => {
                        p.code[open].op = Op::Jump(i as u16 + 1);
                        Op::Return
                    }
                    Block::None => return None,
                }
            } else if equals(word, b"ref") {
                let id = w.number(0, 7)? as usize;
                let width = w.number(1, IMAGE_SIDE)?;
                let height = w.number(1, IMAGE_SIDE)?;
                let data = w.word()?;
                let units = data.units(source);
                if depth != 0
                    || p.refs[id].is_some()
                    || units.len() != (width * height * 6) as usize
                    || units.iter().any(|&c| hex(c).is_none())
                    || w.word().is_some()
                {
                    return None;
                }
                p.refs[id] = Some(Reference {
                    w: width,
                    h: height,
                    rgb: data,
                });
                return Some(None);
            } else if equals(word, b"delay") {
                Op::Delay(w.number(0, 600_000)? as u32)
            } else if equals(word, b"target") {
                Op::Target(w.rest()?)
            } else if equals(word, b"move") {
                let (x, y) = w.xy()?;
                Op::Move(x, y)
            } else if equals(word, b"click") {
                let (x, y) = w.xy()?;
                Op::Click(x, y, w.number(1, 3)? as u8)
            } else if equals(word, b"scroll") {
                let (x, y) = w.xy()?;
                Op::Wheel(x, y, w.number(-20, 20)?)
            } else if equals(word, b"key") {
                Op::Key(w.number(1, 254)? as u8)
            } else if equals(word, b"type") {
                let s = w.rest()?;
                if s.1 - s.0 > 256 {
                    return None;
                }
                Op::Type(s)
            } else if equals(word, b"macro") {
                Op::Macro(w.rest()?)
            } else if equals(word, b"waitimg") || equals(word, b"clickimg") {
                Op::Image(
                    w.search()?,
                    w.number(0, 60_000)? as u32,
                    equals(word, b"clickimg"),
                )
            } else if equals(word, b"set") || equals(word, b"add") {
                Op::Set(
                    w.number(0, 15)? as u8,
                    w.number(-1_000_000, 1_000_000)?,
                    equals(word, b"add"),
                )
            } else if equals(word, b"call") {
                Op::Call(w.number(0, 15)? as u16)
            } else {
                return None;
            };
            w.word().is_none().then_some(Some(instruction))
        };
        if let Some(op) = parse().ok_or(line)? {
            p.code[i] = Instruction { op, line };
            p.len += 1;
        }
    }
    if depth != 0 || p.len == 0 {
        return Err(last_line);
    }
    for ins in &mut p.code[..p.len] {
        match ins.op {
            Op::Call(id) => ins.op = Op::Call(routines[id as usize].ok_or(ins.line)?),
            Op::If(Condition::Image(s), _) | Op::Image(s, _, _) => {
                let r = p.refs[s.id as usize].ok_or(ins.line)?;
                if r.w > s.area.w || r.h > s.area.h {
                    return Err(ins.line);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub(super) enum Outcome {
    Complete,
    Wait(u32),
    Progress,
    Error(u16, &'static [u8]),
}
pub(super) enum Action {
    Done,
    Pending(u32),
    Fail(&'static [u8]),
}
pub(super) trait Host {
    fn action(&mut self, op: Op, elapsed: u32) -> Action;
    fn condition(&mut self, c: Condition) -> Result<bool, &'static [u8]>;
}
#[derive(Clone, Copy)]
enum Frame {
    Loop(u16),
    Call(usize),
}

pub(super) struct Machine {
    pub pc: usize,
    pub stepped: u32,
    vars: [i32; 16],
    depth: usize,
    stack: [Frame; DEPTH],
    started: u64,
    pending: bool,
    stopped: bool,
}

impl Machine {
    pub const fn new() -> Self {
        Self {
            pc: 0,
            stepped: 0,
            vars: [0; 16],
            depth: 0,
            stack: [Frame::Loop(0); DEPTH],
            started: 0,
            pending: false,
            stopped: false,
        }
    }
    pub fn cancel(&mut self) {
        self.stopped = true;
    }
    pub fn shift(&mut self, by: u64) {
        if self.pending {
            self.started += by;
        }
    }
    pub fn tick(&mut self, program: &Program, host: &mut impl Host, now: u64) -> Outcome {
        if self.stopped || self.pc >= program.len {
            return Outcome::Complete;
        }
        let ins = program.code[self.pc];
        if self.stepped >= STEP_LIMIT {
            return Outcome::Error(ins.line, b"Instruction limit reached");
        }
        if !self.pending {
            self.started = now;
        }
        let elapsed = now.saturating_sub(self.started).min(u32::MAX as u64) as u32;
        let mut next = self.pc + 1;
        match ins.op {
            Op::Delay(ms) if elapsed < ms => return self.wait(ms - elapsed),
            Op::Delay(_) => {}
            Op::Set(v, value, add) => {
                let slot = &mut self.vars[v as usize];
                let Some(n) = (if add {
                    slot.checked_add(value)
                } else {
                    Some(value)
                }) else {
                    return Outcome::Error(ins.line, b"Variable overflow");
                };
                *slot = n;
            }
            Op::If(c, dest) => {
                let result = match c {
                    Condition::Eq(v, value) => Ok(self.vars[v as usize] == value),
                    _ => host.condition(c),
                };
                match result {
                    Ok(true) => {}
                    Ok(false) => next = dest as usize,
                    Err(message) => return Outcome::Error(ins.line, message),
                }
            }
            Op::Jump(dest) => next = dest as usize,
            Op::Loop(n) => {
                let Some(slot) = self.stack.get_mut(self.depth) else {
                    return Outcome::Error(ins.line, b"Loop/call nesting limit");
                };
                *slot = Frame::Loop(n);
                self.depth += 1;
            }
            Op::Again(dest) => {
                let Some(Frame::Loop(n)) = self.depth.checked_sub(1).map(|i| &mut self.stack[i])
                else {
                    return Outcome::Error(ins.line, b"Invalid loop state");
                };
                *n -= 1;
                if *n > 0 {
                    next = dest as usize;
                } else {
                    self.depth -= 1;
                }
            }
            Op::Call(dest) => {
                let Some(slot) = self.stack.get_mut(self.depth) else {
                    return Outcome::Error(ins.line, b"Loop/call nesting limit");
                };
                *slot = Frame::Call(next);
                self.depth += 1;
                next = dest as usize;
            }
            Op::Return => {
                let Some(Frame::Call(dest)) = self.depth.checked_sub(1).map(|i| self.stack[i])
                else {
                    return Outcome::Error(ins.line, b"Invalid return state");
                };
                self.depth -= 1;
                next = dest;
            }
            op => match host.action(op, elapsed) {
                Action::Done => {}
                Action::Pending(ms) => return self.wait(ms),
                Action::Fail(message) => return Outcome::Error(ins.line, message),
            },
        }
        self.pc = next;
        self.stepped += 1;
        self.pending = false;
        Outcome::Progress
    }

    fn wait(&mut self, time: u32) -> Outcome {
        self.pending = true;
        Outcome::Wait(time)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Match {
    Missing,
    Ambiguous,
    Unique(i32, i32),
}

pub(super) fn distance(a: u32, b: u32) -> u32 {
    let channel = |shift: u32| ((a >> shift) & 255).abs_diff((b >> shift) & 255);
    channel(0) + channel(8) + channel(16)
}

// Candidate and reference are tightly packed BGRX pixels represented as 0xRRGGBB.
// Reject multiple passing candidates, including overlapping candidates.
pub(super) fn locate(
    screen: &[u32],
    area: Area,
    template: &[u32],
    w: i32,
    h: i32,
    tolerance: u8,
) -> Match {
    if w <= 0
        || h <= 0
        || w > area.w
        || h > area.h
        || screen.len() != (area.w * area.h) as usize
        || template.len() != (w * h) as usize
    {
        return Match::Missing;
    }
    let limit = w as u32 * h as u32 * 3 * tolerance as u32;
    let mut found = Match::Missing;
    for y in 0..=area.h - h {
        for x in 0..=area.w - w {
            // Exact searches can reject a candidate using the last pixel
            // before checking the rows. Skip equal pixels in tolerant scans.
            if limit == 0 {
                let last = ((y + h - 1) * area.w + x + w - 1) as usize;
                if (screen[last] ^ template[template.len() - 1]) & 0x00ff_ffff != 0 {
                    continue;
                }
            }
            let mut error = 0u32;
            'sample: for dy in 0..h {
                let a = ((y + dy) * area.w + x) as usize;
                let b = (dy * w) as usize;
                for (&pixel, &reference) in screen[a..a + w as usize]
                    .iter()
                    .zip(&template[b..b + w as usize])
                {
                    if (pixel ^ reference) & 0x00ff_ffff != 0 {
                        if limit == 0 {
                            error = 1;
                            break 'sample;
                        }
                        error += distance(pixel, reference);
                        if error > limit {
                            break 'sample;
                        }
                    }
                }
            }
            if error <= limit {
                if found != Match::Missing {
                    return Match::Ambiguous;
                }
                found = Match::Unique(area.x + x + w / 2, area.y + y + h / 2);
            }
        }
    }
    found
}

fn local_drive(path: &[u16]) -> bool {
    path.len() >= 3
        && matches!(path[0],65..=90|97..=122)
        && path[1] == 58
        && path[2] == 92
        && !path[3..].contains(&58)
}
pub(super) fn recording_path(path: &[u16], directory: &[u16], out: &mut [u16; 1024]) -> bool {
    let ext = [46u16, 108, 111, 111, 112];
    if !path
        .get(path.len().saturating_sub(5)..)
        .is_some_and(|tail| {
            tail.len() == 5
                && tail
                    .iter()
                    .zip(ext)
                    .all(|(&a, b)| a == b || (matches!(a, 65..=90) && a + 32 == b))
        })
    {
        return false;
    }
    if path.contains(&0) || path.contains(&47) || path.contains(&42) || path.contains(&63) {
        return false;
    }
    let parent = if local_drive(path) {
        &[][..]
    } else {
        if !local_drive(directory)
            || path[0] == 92
            || path.contains(&58)
            || path
                .split(|&c| c == 92)
                .any(|part| part.is_empty() || part == [46, 46] || part.last() == Some(&32))
        {
            return false;
        }
        directory
    };
    if parent.len() + path.len() >= out.len() {
        return false;
    }
    out[..parent.len()].copy_from_slice(parent);
    out[parent.len()..parent.len() + path.len()].copy_from_slice(path);
    out[parent.len() + path.len()] = 0;
    true
}

#[test]
fn guarded_recording_paths() {
    let mut out = [0; 1024];
    let wide = |s: &str| s.encode_utf16().collect::<Vec<_>>();
    let base = wide(r"C:\workflows\");
    assert!(recording_path(
        &wide(r"inputs\sample.LOOP"),
        &base,
        &mut out
    ));
    let expected = wide(r"C:\workflows\inputs\sample.LOOP");
    assert_eq!(&out[..expected.len()], &expected);
    for path in [
        r"..\sample.loop",
        r"\\server\share\sample.loop",
        r"C:sample.loop",
        r"sample.exe",
        r"sample.loop:stream",
        r"sub\.. \sample.loop",
    ] {
        assert!(!recording_path(&wide(path), &base, &mut out));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Stub(Vec<Op>);
    impl Host for Stub {
        fn action(&mut self, op: Op, _: u32) -> Action {
            self.0.push(op);
            Action::Done
        }
        fn condition(&mut self, _: Condition) -> Result<bool, &'static [u8]> {
            Ok(false)
        }
    }
    #[test]
    fn nested_control_flow_and_clock_shift() {
        let mut p = Program::new();
        let source = "routine 0\nif var 0 2\nkey 65\nelse\nkey 66\nend\nend\nloop 3\nadd 0 1\ncall 0\nend\ndelay 100";
        assert_eq!(
            compile(&source.encode_utf16().collect::<Vec<_>>(), &mut p),
            Ok(())
        );
        let mut host = Stub(vec![]);
        let mut m = Machine::new();
        while matches!(m.tick(&p, &mut host, 0), Outcome::Progress) {}
        assert_eq!(host.0, [Op::Key(66), Op::Key(65), Op::Key(66)]);
        m.shift(1000);
        assert!(matches!(m.tick(&p, &mut host, 1050), Outcome::Wait(50)));
        assert!(matches!(m.tick(&p, &mut host, 1100), Outcome::Progress));
        assert!(matches!(m.tick(&p, &mut host, 1100), Outcome::Complete));
    }
    #[test]
    fn validates_whole_workflow() {
        for (s, line) in [
            ("key 65\nclick 0 0 4", 2),
            ("else", 1),
            ("loop 0", 1),
            ("loop 1\nkey 65", 2),
            ("call 2", 1),
            ("target not-quoted", 1),
            ("waitimg 3 0 0 100 100 1 500", 1),
            ("ref 0 1 1 bad", 1),
        ] {
            let mut p = Program::new();
            assert_eq!(
                compile(&s.encode_utf16().collect::<Vec<_>>(), &mut p),
                Err(line),
                "{s}"
            );
        }
    }
    #[test]
    fn matching_rejects_ambiguity() {
        let area = Area {
            x: -4,
            y: 6,
            w: 3,
            h: 1,
        };
        assert_eq!(
            locate(&[0, 1, 2], area, &[1], 1, 1, 0),
            Match::Unique(-3, 6)
        );
        assert_eq!(locate(&[0, 1, 1], area, &[1], 1, 1, 0), Match::Ambiguous);
        assert_eq!(locate(&[0, 1, 1], area, &[2], 1, 1, 0), Match::Missing);
    }
}

#[cfg(test)]
mod runner_tests {
    use super::*;
    struct Retry {
        calls: usize,
    }
    impl Host for Retry {
        fn action(&mut self, op: Op, elapsed: u32) -> Action {
            self.calls += 1;
            match op {
                Op::Image(_, timeout, _) if elapsed < timeout => {
                    Action::Pending(120.min(timeout - elapsed))
                }
                Op::Image(..) => Action::Fail(b"Image missing"),
                _ => Action::Done,
            }
        }
        fn condition(&mut self, _: Condition) -> Result<bool, &'static [u8]> {
            Ok(false)
        }
    }

    #[test]
    fn wait_retry_clock_and_stop() {
        let mut p = Program::new();
        let text = "ref 0 1 1 000000\nclickimg 0 0 0 2 2 0 500\nkey 65";
        assert_eq!(
            compile(&text.encode_utf16().collect::<Vec<_>>(), &mut p),
            Ok(())
        );
        let mut runner = Machine::new();
        let mut host = Retry { calls: 0 };
        assert!(matches!(runner.tick(&p, &mut host, 0), Outcome::Wait(120)));
        runner.shift(800);
        assert!(matches!(
            runner.tick(&p, &mut host, 1260),
            Outcome::Wait(40)
        ));
        assert!(matches!(
            runner.tick(&p, &mut host, 1300),
            Outcome::Error(2, b"Image missing")
        ));
        assert_eq!(runner.pc, 0);
        assert_eq!(runner.stepped, 0);
        runner.cancel();
        assert!(matches!(
            runner.tick(&p, &mut host, 1400),
            Outcome::Complete
        ));
        assert_eq!(host.calls, 3);
        // A new run begins from its initial clock and PC.
        let mut fresh = Machine::new();
        assert!(matches!(
            fresh.tick(&p, &mut host, 5000),
            Outcome::Wait(120)
        ));
    }

    #[test]
    fn instruction_and_recursion_limits() {
        let mut p = Program::new();
        let mut host = Retry { calls: 0 };
        let mut clock = Machine::new();
        let source = "routine 0\ncall 0\nend\ncall 0";
        compile(&source.encode_utf16().collect::<Vec<_>>(), &mut p).unwrap();
        while matches!(clock.tick(&p, &mut host, 0), Outcome::Progress) {}
        assert!(matches!(
            clock.tick(&p, &mut host, 0),
            Outcome::Error(2, b"Loop/call nesting limit")
        ));
        let source = "loop 1000\nloop 1000\nset 0 1\nend\nend";
        compile(&source.encode_utf16().collect::<Vec<_>>(), &mut p).unwrap();
        let mut clock = Machine::new();
        while matches!(clock.tick(&p, &mut host, 0), Outcome::Progress) {}
        assert_eq!(clock.stepped, 100_000);
        assert!(matches!(
            clock.tick(&p, &mut host, 0),
            Outcome::Error(_, b"Instruction limit reached")
        ));
        assert_eq!(host.calls, 0);
    }
}
