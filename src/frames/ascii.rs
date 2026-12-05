#[cfg(not(target_arch = "wasm32"))]
mod adapter;

#[cfg(not(target_arch = "wasm32"))]
pub use adapter::AsciiAdapter;

pub const START: u8 = b':';
pub const END: &[u8] = b"\r\n";
pub const MAX_LINE: usize = 1 + 2 * (1 + 253 + 1) + 2;

const DIGITS: &[u8; 16] = b"0123456789ABCDEF";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub body: Vec<u8>,
    pub lrc: u8,
}

impl Line {
    pub fn is_intact(&self) -> bool {
        lrc(&self.body) == self.lrc
    }
}

pub fn lrc(data: &[u8]) -> u8 {
    data.iter()
        .fold(0u8, |sum, &byte| sum.wrapping_add(byte))
        .wrapping_neg()
}

pub fn line(unit: u8, pdu: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(pdu.len() + 2);
    body.push(unit);
    body.extend_from_slice(pdu);
    body.push(lrc(&body));

    let mut line = Vec::with_capacity(body.len() * 2 + 3);
    line.push(START);
    for byte in body {
        line.push(DIGITS[usize::from(byte >> 4)]);
        line.push(DIGITS[usize::from(byte & 0x0F)]);
    }
    line.extend_from_slice(END);
    line
}

fn nibble(digit: u8) -> Option<u8> {
    char::from(digit)
        .to_digit(16)
        .and_then(|value| u8::try_from(value).ok())
}

pub fn parse(line: &[u8]) -> Option<Line> {
    let digits = line.strip_prefix(&[START])?.strip_suffix(END)?;
    let (pairs, []) = digits.as_chunks::<2>() else {
        return None;
    };
    let mut body = pairs
        .iter()
        .map(|&[high, low]| Some((nibble(high)? << 4) | nibble(low)?))
        .collect::<Option<Vec<u8>>>()?;
    let lrc = body.pop()?;
    (body.len() >= 2).then_some(Line { body, lrc })
}

#[cfg(test)]
mod tests {
    use super::{Line, MAX_LINE, line, lrc, parse};
    use crate::frames::{request_pdu, response_pdu};
    use tokio_modbus::{ExceptionCode, Request, Response};

    #[test]
    fn the_lrc_is_the_twos_complement_of_the_byte_sum() {
        assert_eq!(lrc(&[]), 0);
        assert_eq!(lrc(&[0x01, 0x03, 0x00, 0x00, 0x00, 0x0A]), 0xF2);
        assert_eq!(lrc(&[0x11, 0x03, 0x00, 0x6B, 0x00, 0x03]), 0x7E);
        assert_eq!(lrc(&[0xFF, 0xFF, 0x02]), 0x00);
    }

    #[test]
    fn lines_are_uppercase_hex_between_a_colon_and_crlf() {
        assert_eq!(
            line(1, &request_pdu(&Request::ReadHoldingRegisters(100, 2))),
            b":01030064000296\r\n"
        );
        assert_eq!(
            line(0x11, &request_pdu(&Request::ReadHoldingRegisters(0x6B, 3))),
            b":1103006B00037E\r\n"
        );
        assert_eq!(
            line(
                1,
                &response_pdu(0x03, &Err(ExceptionCode::IllegalDataAddress))
            ),
            b":0183027A\r\n"
        );
    }

    #[test]
    fn lines_decode_back_to_the_unit_and_pdu() {
        let pdus = [
            request_pdu(&Request::ReadCoils(8, 10)),
            request_pdu(&Request::WriteMultipleRegisters(
                5,
                vec![0x1234, 0xABCD].into(),
            )),
            response_pdu(0x03, &Ok(Response::ReadHoldingRegisters(vec![7, 0x0102]))),
            response_pdu(0x04, &Err(ExceptionCode::ServerDeviceBusy)),
            vec![0x41; 253],
        ];
        for pdu in pdus {
            let wire = line(0xF7, &pdu);
            assert!(wire.len() <= MAX_LINE);
            let parsed = parse(&wire).unwrap();
            assert!(parsed.is_intact());
            assert_eq!(parsed.body.split_first(), Some((&0xF7, pdu.as_slice())));
        }
    }

    #[test]
    fn a_wrong_lrc_still_parses_but_is_not_intact() {
        let parsed = parse(b":01030064000297\r\n").unwrap();
        assert_eq!(
            parsed,
            Line {
                body: vec![0x01, 0x03, 0x00, 0x64, 0x00, 0x02],
                lrc: 0x97,
            }
        );
        assert!(!parsed.is_intact());
    }

    #[test]
    fn lowercase_digits_are_accepted() {
        assert_eq!(parse(b":1103006b00037e\r\n"), parse(b":1103006B00037E\r\n"));
        assert!(parse(b":1103006b00037e\r\n").unwrap().is_intact());
    }

    #[test]
    fn malformed_lines_are_rejected() {
        let lines: [&[u8]; 11] = [
            b"",
            b":",
            b":\r\n",
            b":01\r\n",
            b":0103\r\n",
            b"01030064000296\r\n",
            b":01030064000296",
            b":01030064000296\r",
            b":0103006400029\r\n",
            b":0103006400G296\r\n",
            b":01030064+00296\r\n",
        ];
        for line in lines {
            assert_eq!(parse(line), None, "{:?}", String::from_utf8_lossy(line));
        }
    }
}
