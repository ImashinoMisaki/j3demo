use super::*;

pub(super) fn install_virtual_resource_stream(
    env_ptr: *mut jni::sys::JNIEnv,
    file_input_stream: jobject,
    path: &str,
    bytes: &[u8],
) -> Result<i64> {
    let handle = NEXT_VIRTUAL_RESOURCE_STREAM_HANDLE.fetch_sub(1, Ordering::SeqCst);
    virtual_resource_streams()
        .lock()
        .map_err(|_| anyhow!("virtual resource stream registry poisoned"))?
        .insert(
            handle,
            VirtualResourceFileStream {
                path: path.to_owned(),
                bytes: bytes.to_vec(),
                position: 0,
            },
        );
    set_virtual_file_input_stream_handle(env_ptr, file_input_stream, handle)?;
    Ok(handle)
}

pub(super) fn read_virtual_resource_stream_byte(
    env_ptr: *mut jni::sys::JNIEnv,
    file_input_stream: jobject,
) -> Result<Option<jint>> {
    let Some(handle) = virtual_file_input_stream_handle(env_ptr, file_input_stream)? else {
        return Ok(None);
    };
    let mut streams = virtual_resource_streams()
        .lock()
        .map_err(|_| anyhow!("virtual resource stream registry poisoned"))?;
    let Some(stream) = streams.get_mut(&handle) else {
        return Ok(None);
    };
    if stream.position >= stream.bytes.len() {
        return Ok(Some(-1));
    }
    let value = stream.bytes[stream.position];
    stream.position += 1;
    Ok(Some(jint::from(value)))
}

pub(super) fn read_virtual_resource_stream_bytes(
    env_ptr: *mut jni::sys::JNIEnv,
    file_input_stream: jobject,
    byte_array: jbyteArray,
    offset: jint,
    length: jint,
) -> Result<Option<jint>> {
    let Some(handle) = virtual_file_input_stream_handle(env_ptr, file_input_stream)? else {
        return Ok(None);
    };
    if byte_array.is_null() {
        bail!("FileInputStream.readBytes byte array pointer is null");
    }
    if offset < 0 || length < 0 {
        bail!("FileInputStream.readBytes received negative offset/length");
    }

    let mut streams = virtual_resource_streams()
        .lock()
        .map_err(|_| anyhow!("virtual resource stream registry poisoned"))?;
    let Some(stream) = streams.get_mut(&handle) else {
        return Ok(None);
    };
    if stream.position >= stream.bytes.len() {
        return Ok(Some(-1));
    }

    let requested = usize::try_from(length)
        .context("FileInputStream.readBytes length does not fit into usize")?;
    let available = stream.bytes.len().saturating_sub(stream.position);
    let copy_len = requested.min(available);
    let bytes = stream.bytes[stream.position..stream.position + copy_len]
        .iter()
        .map(|byte| *byte as i8)
        .collect::<Vec<_>>();
    stream.position += copy_len;
    drop(streams);

    with_jni_env(env_ptr, |env| {
        let byte_array =
            std::mem::ManuallyDrop::new(unsafe { JByteArray::from_raw(env, byte_array) });
        byte_array
            .set_region(env, offset, &bytes)
            .context("failed to copy virtual resource bytes into Java byte[]")?;
        Ok(())
    })?;

    let count = jint::try_from(copy_len).context("virtual resource read length exceeds jint")?;
    Ok(Some(count))
}

pub(super) fn skip_virtual_resource_stream(
    env_ptr: *mut jni::sys::JNIEnv,
    file_input_stream: jobject,
    count: jlong,
) -> Result<Option<jlong>> {
    let Some(handle) = virtual_file_input_stream_handle(env_ptr, file_input_stream)? else {
        return Ok(None);
    };
    let mut streams = virtual_resource_streams()
        .lock()
        .map_err(|_| anyhow!("virtual resource stream registry poisoned"))?;
    let Some(stream) = streams.get_mut(&handle) else {
        return Ok(None);
    };
    let requested = if count <= 0 {
        0usize
    } else {
        usize::try_from(count).unwrap_or(usize::MAX)
    };
    let available = stream.bytes.len().saturating_sub(stream.position);
    let skipped = requested.min(available);
    stream.position += skipped;
    let skipped = jlong::try_from(skipped).context("skipped byte count exceeds jlong")?;
    Ok(Some(skipped))
}

pub(super) fn available_virtual_resource_stream(
    env_ptr: *mut jni::sys::JNIEnv,
    file_input_stream: jobject,
) -> Result<Option<jint>> {
    let Some(handle) = virtual_file_input_stream_handle(env_ptr, file_input_stream)? else {
        return Ok(None);
    };
    let streams = virtual_resource_streams()
        .lock()
        .map_err(|_| anyhow!("virtual resource stream registry poisoned"))?;
    let Some(stream) = streams.get(&handle) else {
        return Ok(None);
    };
    let available = stream.bytes.len().saturating_sub(stream.position);
    let available = available.min(jint::MAX as usize);
    let available =
        jint::try_from(available).context("available byte count exceeds jint unexpectedly")?;
    Ok(Some(available))
}

pub(super) fn virtual_resource_stream_length(
    env_ptr: *mut jni::sys::JNIEnv,
    file_input_stream: jobject,
) -> Result<Option<jlong>> {
    let Some(handle) = virtual_file_input_stream_handle(env_ptr, file_input_stream)? else {
        return Ok(None);
    };
    let streams = virtual_resource_streams()
        .lock()
        .map_err(|_| anyhow!("virtual resource stream registry poisoned"))?;
    let Some(stream) = streams.get(&handle) else {
        return Ok(None);
    };
    let length =
        jlong::try_from(stream.bytes.len()).context("virtual resource length exceeds jlong")?;
    Ok(Some(length))
}

pub(super) fn virtual_resource_stream_position(
    env_ptr: *mut jni::sys::JNIEnv,
    file_input_stream: jobject,
) -> Result<Option<jlong>> {
    let Some(handle) = virtual_file_input_stream_handle(env_ptr, file_input_stream)? else {
        return Ok(None);
    };
    let streams = virtual_resource_streams()
        .lock()
        .map_err(|_| anyhow!("virtual resource stream registry poisoned"))?;
    let Some(stream) = streams.get(&handle) else {
        return Ok(None);
    };
    let position = jlong::try_from(stream.position)
        .context("virtual resource stream position exceeds jlong")?;
    Ok(Some(position))
}

pub(super) fn close_virtual_resource_stream(
    env_ptr: *mut jni::sys::JNIEnv,
    file_descriptor: jobject,
) -> Result<bool> {
    let Some(handle) = virtual_file_descriptor_handle(env_ptr, file_descriptor)? else {
        return Ok(false);
    };

    let removed = virtual_resource_streams()
        .lock()
        .map_err(|_| anyhow!("virtual resource stream registry poisoned"))?
        .remove(&handle);
    clear_virtual_file_descriptor_handle(env_ptr, file_descriptor)?;

    if let Some(stream) = removed {
        log_event(
            "native-hook.hit",
            format!(
                "source=FileDescriptor.close0 handle={} path={} kind=virtual-resource",
                handle, stream.path
            ),
        );
    }

    Ok(true)
}

fn virtual_file_input_stream_handle(
    env_ptr: *mut jni::sys::JNIEnv,
    file_input_stream: jobject,
) -> Result<Option<i64>> {
    if file_input_stream.is_null() {
        bail!("FileInputStream object pointer is null");
    }

    with_jni_env(env_ptr, |env| {
        let file_input_stream =
            std::mem::ManuallyDrop::new(unsafe { JObject::from_raw(env, file_input_stream) });
        let descriptor = env
            .get_field(
                &*file_input_stream,
                JNIString::new("fd"),
                jni::jni_sig!("Ljava/io/FileDescriptor;"),
            )
            .context("failed to read FileInputStream.fd field")?
            .l()
            .context("FileInputStream.fd was not a FileDescriptor object")?;
        if descriptor.is_null() {
            return Ok(None);
        }
        virtual_file_descriptor_handle(env.get_raw(), descriptor.into_raw())
    })
}

fn virtual_file_descriptor_handle(
    env_ptr: *mut jni::sys::JNIEnv,
    file_descriptor: jobject,
) -> Result<Option<i64>> {
    if file_descriptor.is_null() {
        return Ok(None);
    }

    with_jni_env(env_ptr, |env| {
        let file_descriptor =
            std::mem::ManuallyDrop::new(unsafe { JObject::from_raw(env, file_descriptor) });
        let handle = env
            .get_field(
                &*file_descriptor,
                JNIString::new("handle"),
                jni::jni_sig!("J"),
            )
            .context("failed to read FileDescriptor.handle field")?
            .j()
            .context("FileDescriptor.handle was not a long")?;
        let fd = env
            .get_field(&*file_descriptor, JNIString::new("fd"), jni::jni_sig!("I"))
            .context("failed to read FileDescriptor.fd field")?
            .i()
            .context("FileDescriptor.fd was not an int")?;
        if fd == VIRTUAL_RESOURCE_FD_SENTINEL && handle <= -2 {
            Ok(Some(handle))
        } else {
            Ok(None)
        }
    })
}

fn set_virtual_file_input_stream_handle(
    env_ptr: *mut jni::sys::JNIEnv,
    file_input_stream: jobject,
    handle: i64,
) -> Result<()> {
    if file_input_stream.is_null() {
        bail!("FileInputStream object pointer is null");
    }

    with_jni_env(env_ptr, |env| {
        let file_input_stream =
            std::mem::ManuallyDrop::new(unsafe { JObject::from_raw(env, file_input_stream) });
        let descriptor = env
            .get_field(
                &*file_input_stream,
                JNIString::new("fd"),
                jni::jni_sig!("Ljava/io/FileDescriptor;"),
            )
            .context("failed to read FileInputStream.fd field for virtual resource stream")?
            .l()
            .context("FileInputStream.fd was not a FileDescriptor object")?;
        if descriptor.is_null() {
            bail!("FileInputStream.fd is null");
        }
        env.set_field(
            &descriptor,
            JNIString::new("handle"),
            jni::jni_sig!("J"),
            JValue::Long(handle),
        )
        .context("failed to set FileDescriptor.handle for virtual resource stream")?;
        env.set_field(
            &descriptor,
            JNIString::new("fd"),
            jni::jni_sig!("I"),
            JValue::Int(VIRTUAL_RESOURCE_FD_SENTINEL),
        )
        .context("failed to set FileDescriptor.fd for virtual resource stream")?;
        Ok(())
    })
}

fn clear_virtual_file_descriptor_handle(
    env_ptr: *mut jni::sys::JNIEnv,
    file_descriptor: jobject,
) -> Result<()> {
    if file_descriptor.is_null() {
        return Ok(());
    }

    with_jni_env(env_ptr, |env| {
        let file_descriptor =
            std::mem::ManuallyDrop::new(unsafe { JObject::from_raw(env, file_descriptor) });
        env.set_field(
            &*file_descriptor,
            JNIString::new("handle"),
            jni::jni_sig!("J"),
            JValue::Long(0),
        )
        .context("failed to clear FileDescriptor.handle for virtual resource stream")?;
        env.set_field(
            &*file_descriptor,
            JNIString::new("fd"),
            jni::jni_sig!("I"),
            JValue::Int(-1),
        )
        .context("failed to clear FileDescriptor.fd for virtual resource stream")?;
        Ok(())
    })
}
