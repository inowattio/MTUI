use super::{END, MAX_LINE, START, line, parse};
use crate::frames::rtu;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll, ready};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

const CHUNK: usize = 256;

#[derive(Debug)]
pub struct AsciiAdapter<T> {
    inner: T,
    outgoing: Vec<u8>,
    sent: usize,
    partial: Vec<u8>,
    incoming: Vec<u8>,
    taken: usize,
}

impl<T> AsciiAdapter<T> {
    pub const fn new(inner: T) -> Self {
        Self {
            inner,
            outgoing: Vec::new(),
            sent: 0,
            partial: Vec::new(),
            incoming: Vec::new(),
            taken: 0,
        }
    }

    fn pending(&self) -> &[u8] {
        self.incoming.get(self.taken..).unwrap_or_default()
    }

    fn absorb(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            if byte == START {
                self.partial.clear();
            }
            if byte == START || !self.partial.is_empty() {
                self.extend(byte);
            }
        }
    }

    fn extend(&mut self, byte: u8) {
        self.partial.push(byte);
        if self.partial.ends_with(END) {
            self.accept();
        } else if self.partial.len() >= MAX_LINE {
            log::warn!("Dropped an oversized ASCII frame");
            self.partial.clear();
        }
    }

    fn accept(&mut self) {
        let parsed = parse(&self.partial);
        self.partial.clear();
        let Some(parsed) = parsed else {
            log::warn!("Dropped a malformed ASCII frame");
            return;
        };
        if !parsed.is_intact() {
            log::warn!("Dropped an ASCII frame with a bad LRC");
            return;
        }
        if let Some((&unit, pdu)) = parsed.body.split_first()
            && self.pending().is_empty()
        {
            self.incoming = rtu(unit, pdu);
            self.taken = 0;
        }
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for AsciiAdapter<T> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        while this.pending().is_empty() {
            let mut chunk = [0u8; CHUNK];
            let mut chunk = ReadBuf::new(&mut chunk);
            ready!(Pin::new(&mut this.inner).poll_read(cx, &mut chunk))?;
            if chunk.filled().is_empty() {
                return Poll::Ready(Ok(()));
            }
            this.absorb(chunk.filled());
        }
        let pending = this.pending();
        let count = pending.len().min(buf.remaining());
        buf.put_slice(&pending[..count]);
        this.taken += count;
        Poll::Ready(Ok(()))
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for AsciiAdapter<T> {
    fn poll_write(
        self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let frame = buf
            .len()
            .checked_sub(2)
            .and_then(|end| buf.get(..end))
            .and_then(<[u8]>::split_first);
        let Some((&unit, pdu)) = frame.filter(|(_, pdu)| !pdu.is_empty()) else {
            return Poll::Ready(Err(io::ErrorKind::InvalidInput.into()));
        };
        this.outgoing = line(unit, pdu);
        this.sent = 0;
        this.partial.clear();
        this.incoming.clear();
        this.taken = 0;
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        while let Some(rest) = this
            .outgoing
            .get(this.sent..)
            .filter(|rest| !rest.is_empty())
        {
            let written = ready!(Pin::new(&mut this.inner).poll_write(cx, rest))?;
            if written == 0 {
                return Poll::Ready(Err(io::ErrorKind::WriteZero.into()));
            }
            this.sent += written;
        }
        Pin::new(&mut this.inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        this.outgoing.clear();
        this.sent = 0;
        Pin::new(&mut this.inner).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{AsciiAdapter, MAX_LINE, line};
    use std::io;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    use std::time::Duration;
    use tokio::io::{
        AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
        DuplexStream, ReadBuf, duplex,
    };
    use tokio::time::timeout;
    use tokio_modbus::client::{Client, Context as Modbus, Reader, Writer, rtu};
    use tokio_modbus::slave::{Slave, SlaveContext};
    use tokio_modbus::{ExceptionCode, Request, Response};

    const WAIT: Duration = Duration::from_secs(5);
    const QUIET: Duration = Duration::from_millis(150);

    fn link(pipe: usize) -> (Modbus, BufReader<DuplexStream>) {
        let (near, far) = duplex(pipe);
        (
            rtu::attach_slave(AsciiAdapter::new(near), Slave(1)),
            BufReader::new(far),
        )
    }

    async fn request(device: &mut BufReader<DuplexStream>) -> Vec<u8> {
        let mut line = Vec::new();
        timeout(WAIT, device.read_until(b'\n', &mut line))
            .await
            .unwrap()
            .unwrap();
        line
    }

    async fn reply(device: &mut BufReader<DuplexStream>, chunks: &[&[u8]]) {
        for chunk in chunks {
            device.get_mut().write_all(chunk).await.unwrap();
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test]
    async fn a_read_travels_as_an_ascii_line_and_comes_back_as_registers() {
        let (mut client, mut device) = link(64);
        let served = tokio::spawn(async move {
            let asked = request(&mut device).await;
            reply(&mut device, &[b":01030400070102EE\r\n"]).await;
            asked
        });
        let words = timeout(WAIT, client.read_holding_registers(100, 2))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(words, vec![7, 0x0102]);
        assert_eq!(served.await.unwrap(), b":01030064000296\r\n");
    }

    #[tokio::test]
    async fn writes_and_coils_round_trip() {
        let (mut client, mut device) = link(64);
        let served = tokio::spawn(async move {
            let mut asked = vec![request(&mut device).await];
            reply(&mut device, &[b":011000050002E8\r\n"]).await;
            asked.push(request(&mut device).await);
            reply(&mut device, &[b":0101020D01EE\r\n"]).await;
            asked
        });
        timeout(WAIT, client.write_multiple_registers(5, &[0x1234, 0xABCD]))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let coils = timeout(WAIT, client.read_coils(0, 9))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(
            coils,
            [true, false, true, true, false, false, false, false, true]
        );
        assert_eq!(
            served.await.unwrap(),
            [
                b":011000050002041234ABCD26\r\n".to_vec(),
                b":010100000009F5\r\n".to_vec(),
            ]
        );
    }

    #[tokio::test]
    async fn replies_split_across_chunks_are_joined() {
        let (mut client, mut device) = link(64);
        tokio::spawn(async move {
            request(&mut device).await;
            reply(&mut device, &[b":0103", b"0400070102EE\r", b"\n"]).await;
            device
        });
        let words = timeout(WAIT, client.read_holding_registers(100, 2))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(words, vec![7, 0x0102]);
    }

    #[tokio::test]
    async fn a_tiny_pipe_still_carries_whole_lines() {
        let (mut client, mut device) = link(1);
        let served = tokio::spawn(async move {
            let asked = request(&mut device).await;
            reply(&mut device, &[b":01030400070102EE\r\n"]).await;
            asked
        });
        let words = timeout(WAIT, client.read_holding_registers(100, 2))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(words, vec![7, 0x0102]);
        assert_eq!(served.await.unwrap(), b":01030064000296\r\n");
    }

    #[tokio::test]
    async fn noise_and_restarted_lines_are_skipped() {
        let (mut client, mut device) = link(64);
        tokio::spawn(async move {
            request(&mut device).await;
            reply(
                &mut device,
                &[b"\x00\xFFjunk\r\n", b":0103FF", b":01030400070102EE\r\n"],
            )
            .await;
            device
        });
        let words = timeout(WAIT, client.read_holding_registers(100, 2))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(words, vec![7, 0x0102]);
    }

    #[tokio::test]
    async fn a_reply_with_a_bad_lrc_is_dropped_and_the_next_line_is_used() {
        let (mut client, mut device) = link(64);
        tokio::spawn(async move {
            request(&mut device).await;
            reply(
                &mut device,
                &[b":01030400090102EE\r\n:0103040007G102EE\r\n:01030400070102EE\r\n"],
            )
            .await;
            device
        });
        let words = timeout(WAIT, client.read_holding_registers(100, 2))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(words, vec![7, 0x0102]);
    }

    #[tokio::test]
    async fn the_first_of_two_intact_replies_wins() {
        let (mut client, mut device) = link(64);
        tokio::spawn(async move {
            request(&mut device).await;
            reply(
                &mut device,
                &[b":01030400070102EE\r\n:01030400090102EC\r\n"],
            )
            .await;
            device
        });
        let words = timeout(WAIT, client.read_holding_registers(100, 2))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(words, vec![7, 0x0102]);
    }

    #[tokio::test]
    async fn a_full_size_reply_round_trips() {
        let (mut client, mut device) = link(64);
        let mut pdu = vec![3u8, 250];
        pdu.extend((0..125u16).flat_map(u16::to_be_bytes));
        let wire = line(1, &pdu);
        assert_eq!(wire.len(), MAX_LINE - 2);
        tokio::spawn(async move {
            request(&mut device).await;
            reply(&mut device, &[&wire]).await;
            device
        });
        let words = timeout(WAIT, client.read_holding_registers(0, 125))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(words, (0..125u16).collect::<Vec<_>>());
    }

    #[tokio::test]
    async fn a_late_line_ending_does_not_complete_an_abandoned_reply() {
        let (near, far) = duplex(64);
        let mut adapter = AsciiAdapter::new(near);
        let mut device = BufReader::new(far);
        let mut frame = [0u8; 8];

        adapter
            .write_all(&[1, 3, 0, 100, 0, 2, 0, 0])
            .await
            .unwrap();
        adapter.flush().await.unwrap();
        request(&mut device).await;
        reply(&mut device, &[b":0103020009F1\r"]).await;
        assert!(timeout(QUIET, adapter.read(&mut frame)).await.is_err());

        adapter.write_all(&[1, 3, 0, 0, 0, 1, 0, 0]).await.unwrap();
        adapter.flush().await.unwrap();
        request(&mut device).await;
        reply(&mut device, &[b"\n"]).await;
        assert!(timeout(QUIET, adapter.read(&mut frame)).await.is_err());
    }

    #[tokio::test]
    async fn a_lone_bad_reply_leaves_the_request_unanswered() {
        let (mut client, mut device) = link(64);
        let served = tokio::spawn(async move {
            request(&mut device).await;
            reply(&mut device, &[b":01030400070102EF\r\n"]).await;
            device
        });
        let pending = timeout(QUIET, client.read_holding_registers(100, 2)).await;
        assert!(pending.is_err());
        drop(served.await.unwrap());
    }

    #[tokio::test]
    async fn an_oversized_line_is_dropped_without_stalling_the_link() {
        let (mut client, mut device) = link(64);
        tokio::spawn(async move {
            request(&mut device).await;
            let noise = [b":".as_slice(), &[b'0'; 2002], b"\r\n"].concat();
            reply(&mut device, &[&noise, b":01030400070102EE\r\n"]).await;
            device
        });
        let words = timeout(WAIT, client.read_holding_registers(100, 2))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(words, vec![7, 0x0102]);
    }

    #[tokio::test]
    async fn exceptions_pass_through_ascii_framing() {
        let (mut client, mut device) = link(64);
        tokio::spawn(async move {
            request(&mut device).await;
            reply(&mut device, &[b":0183027A\r\n"]).await;
            device
        });
        let outcome = timeout(WAIT, client.read_holding_registers(100, 2))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(outcome, Err(ExceptionCode::IllegalDataAddress));
    }

    #[tokio::test]
    async fn custom_functions_survive_split_replies() {
        let (mut client, mut device) = link(64);
        let served = tokio::spawn(async move {
            let asked = request(&mut device).await;
            reply(&mut device, &[b":0141", b"DEADBEEF", b"86\r\n"]).await;
            asked
        });
        let response = timeout(WAIT, client.call(Request::Custom(0x41, vec![0x01].into())))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(
            response,
            Response::Custom(0x41, vec![0xDE, 0xAD, 0xBE, 0xEF].into())
        );
        assert_eq!(served.await.unwrap(), b":014101BD\r\n");
    }

    #[tokio::test]
    async fn the_unit_override_travels_in_the_line() {
        let (mut client, mut device) = link(64);
        let served = tokio::spawn(async move {
            let asked = request(&mut device).await;
            reply(&mut device, &[b":0903020007EB\r\n"]).await;
            asked
        });
        client.set_slave(Slave(9));
        let words = timeout(WAIT, client.read_holding_registers(0, 1))
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(words, vec![7]);
        assert_eq!(served.await.unwrap(), b":090300000001F3\r\n");
    }

    #[tokio::test]
    async fn a_late_reply_to_an_abandoned_request_is_not_served_to_the_next_one() {
        let (near, far) = duplex(64);
        let mut adapter = AsciiAdapter::new(near);
        let mut device = BufReader::new(far);

        adapter
            .write_all(&[1, 3, 0, 100, 0, 2, 0, 0])
            .await
            .unwrap();
        adapter.flush().await.unwrap();
        request(&mut device).await;
        reply(&mut device, &[b":01030400070102EE\r\n:0103"]).await;
        let mut first = [0u8; 3];
        timeout(WAIT, adapter.read_exact(&mut first))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(first, [1, 3, 4]);

        adapter.write_all(&[1, 3, 0, 0, 0, 1, 0, 0]).await.unwrap();
        adapter.flush().await.unwrap();
        assert_eq!(request(&mut device).await, b":010300000001FB\r\n");
        reply(&mut device, &[b":0103020009F1\r\n"]).await;
        let mut second = [0u8; 7];
        timeout(WAIT, adapter.read_exact(&mut second))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(second.to_vec(), crate::frames::rtu(1, &[3, 2, 0, 9]));
    }

    #[tokio::test]
    async fn an_unsent_request_is_replaced_by_the_next_one() {
        let (near, far) = duplex(1);
        let mut adapter = AsciiAdapter::new(near);
        let mut device = BufReader::new(far);

        adapter
            .write_all(&[1, 3, 0, 100, 0, 2, 0, 0])
            .await
            .unwrap();
        assert!(timeout(QUIET, adapter.flush()).await.is_err());

        adapter.write_all(&[1, 3, 0, 0, 0, 1, 0, 0]).await.unwrap();
        let flushed = tokio::spawn(async move {
            timeout(WAIT, adapter.flush()).await.unwrap().unwrap();
            adapter
        });
        let mut wire = request(&mut device).await;
        let restart = wire.iter().rposition(|&byte| byte == b':').unwrap();
        assert_eq!(wire.split_off(restart), b":010300000001FB\r\n");
        assert!(b":01030064000296\r\n".starts_with(&wire));
        drop(flushed.await.unwrap());
    }

    #[tokio::test]
    async fn shutting_down_does_not_wait_for_an_unsent_request() {
        let (near, far) = duplex(1);
        let mut adapter = AsciiAdapter::new(near);
        adapter
            .write_all(&[1, 3, 0, 100, 0, 2, 0, 0])
            .await
            .unwrap();
        assert!(timeout(QUIET, adapter.flush()).await.is_err());
        timeout(WAIT, adapter.shutdown()).await.unwrap().unwrap();
        drop(far);
    }

    #[tokio::test]
    async fn frames_shorter_than_a_unit_a_function_and_a_crc_are_refused() {
        let (near, _far) = duplex(64);
        let mut adapter = AsciiAdapter::new(near);
        for frame in [&[][..], &[1], &[1, 3], &[1, 3, 0]] {
            let error = adapter.write(frame).await.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        }
    }

    #[derive(Debug)]
    struct Canned {
        reads: Vec<Vec<u8>>,
        polls: usize,
    }

    impl AsyncRead for Canned {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            self.polls += 1;
            if !self.reads.is_empty() {
                buf.put_slice(&self.reads.remove(0));
            }
            Poll::Ready(Ok(()))
        }
    }

    impl AsyncWrite for Canned {
        fn poll_write(
            self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<io::Result<usize>> {
            Poll::Ready(Ok(buf.len()))
        }

        fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn a_small_read_buffer_drains_the_frame_before_the_port_is_read_again() {
        let mut adapter = AsciiAdapter::new(Canned {
            reads: vec![b":0103".to_vec(), b"0400070102EE\r\n".to_vec()],
            polls: 0,
        });
        let mut frame = Vec::new();
        for _ in 0..3 {
            let mut piece = [0u8; 3];
            assert_eq!(adapter.read(&mut piece).await.unwrap(), 3);
            frame.extend(piece);
        }
        assert_eq!(adapter.inner.polls, 2);
        assert_eq!(frame, crate::frames::rtu(1, &[3, 4, 0, 7, 1, 2]));

        let mut end = [0u8; 3];
        assert_eq!(adapter.read(&mut end).await.unwrap(), 0);
        assert_eq!(adapter.inner.polls, 3);
    }
}
