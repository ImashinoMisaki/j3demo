use std::{
    io::{self, Write},
    pin::Pin,
    task::{Context, Poll},
};

use hex::encode as hex_encode;
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tokio::io::{AsyncRead, ReadBuf};

use crate::types::UploadProgressEvent;
use crate::util::{emit_upload_event, format_bytes};

pub(crate) struct HashingWriter<W> {
    inner: W,
    hasher: Sha256,
    written_bytes: u64,
}

impl<W> HashingWriter<W> {
    pub(crate) fn new(inner: W) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
            written_bytes: 0,
        }
    }

    pub(crate) fn into_parts(self) -> (W, String, u64) {
        (
            self.inner,
            hex_encode(self.hasher.finalize()),
            self.written_bytes,
        )
    }
}

impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buf)?;
        if written > 0 {
            self.hasher.update(&buf[..written]);
            self.written_bytes += written as u64;
        }
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

pub(crate) struct UploadProgressReader<R> {
    inner: R,
    app: AppHandle,
    upload_id: String,
    total_bytes: u64,
    read_bytes: u64,
    last_emitted_bytes: u64,
}

impl<R> UploadProgressReader<R> {
    pub(crate) fn new(inner: R, app: AppHandle, upload_id: String, total_bytes: u64) -> Self {
        Self {
            inner,
            app,
            upload_id,
            total_bytes,
            read_bytes: 0,
            last_emitted_bytes: 0,
        }
    }

    fn maybe_emit_progress(&mut self) {
        if self.read_bytes == 0 {
            return;
        }

        if self.read_bytes != self.total_bytes
            && self.read_bytes.saturating_sub(self.last_emitted_bytes)
                < crate::PROGRESS_EMIT_INTERVAL_BYTES
        {
            return;
        }

        self.last_emitted_bytes = self.read_bytes;
        emit_upload_event(
            &self.app,
            UploadProgressEvent {
                upload_id: self.upload_id.clone(),
                stage: "uploading".to_owned(),
                bytes_processed: self.read_bytes,
                total_bytes: self.total_bytes,
                message: format!(
                    "正在上传压缩文件 {} / {}",
                    format_bytes(self.read_bytes),
                    format_bytes(self.total_bytes)
                ),
                sha256: None,
                compressed_size_bytes: Some(self.total_bytes),
                artifact_id: None,
                deduplicated: None,
                storage_encoding: Some("zstd".to_owned()),
                compression_ratio: None,
            },
        );
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for UploadProgressReader<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let filled_before = buf.filled().len();
        let poll = Pin::new(&mut self.inner).poll_read(cx, buf);

        if let Poll::Ready(Ok(())) = &poll {
            let filled_after = buf.filled().len();
            let just_read = filled_after.saturating_sub(filled_before);
            if just_read > 0 {
                self.read_bytes += just_read as u64;
                self.maybe_emit_progress();
            }
        }

        poll
    }
}
