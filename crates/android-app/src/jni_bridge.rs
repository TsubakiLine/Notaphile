use crate::input_queue::{self, PickedImage, PickedPdf};
use android_activity::AndroidApp;
use ink_engine::{unpack_packed_motion_batch, MOTION_SAMPLE_FLOAT_STRIDE};
use jni::objects::{JByteArray, JClass, JFloatArray, JLongArray, JObject, JString, JValue};
use jni::sys::{jfloat, jint};
use jni::{JNIEnv, JavaVM};

fn clear_jni_exception(env: &mut JNIEnv) {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
}

#[no_mangle]
pub extern "system" fn Java_com_notaphile_app_NotaphileActivity_nativePushMotionBatch<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    floats: JFloatArray<'local>,
    timestamps_us: JLongArray<'local>,
    count: jint,
) {
    if count <= 0 {
        return;
    }
    let count_usize = count as usize;
    let needed_floats = count_usize.saturating_mul(MOTION_SAMPLE_FLOAT_STRIDE);

    let float_len = env.get_array_length(&floats).unwrap_or(0) as usize;
    let ts_len = env.get_array_length(&timestamps_us).unwrap_or(0) as usize;
    if float_len < needed_floats || ts_len < count_usize {
        return;
    }

    let mut float_buf = vec![0.0_f32; needed_floats];
    let mut ts_buf = vec![0_i64; count_usize];

    if env
        .get_float_array_region(&floats, 0, &mut float_buf)
        .is_err()
    {
        return;
    }
    if env
        .get_long_array_region(&timestamps_us, 0, &mut ts_buf)
        .is_err()
    {
        return;
    }

    let samples = unpack_packed_motion_batch(&float_buf, &ts_buf, count_usize);
    input_queue::global().push_batch(samples);
}

#[no_mangle]
pub extern "system" fn Java_com_notaphile_app_NotaphileActivity_nativeSetDisplayMetrics<'local>(
    _env: JNIEnv<'local>,
    _class: JClass<'local>,
    density: jfloat,
    refresh_rate_hz: jfloat,
) {
    input_queue::global().set_display_metrics(density, refresh_rate_hz);
}

#[no_mangle]
pub extern "system" fn Java_com_notaphile_app_NotaphileActivity_nativeOnImagePicked<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
    bytes: JByteArray<'local>,
) {
    let Ok(raw_bytes) = env.convert_byte_array(bytes) else {
        return;
    };
    match renderer::decode_image_or_gif(&raw_bytes) {
        Ok(decoded) => {
            input_queue::global().push_picked_image(PickedImage {
                width_px: decoded.width_px,
                height_px: decoded.height_px,
                rgba_pixels: decoded.rgba_pixels,
                first_frame_delay_ms: decoded.first_frame_delay_ms,
                anim_frames: decoded.anim_frames,
            });
        }
        Err(err) => {
            log::error!("Failed to decode SAF picked image: {err}");
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_notaphile_app_NotaphileActivity_nativeOnTranscriptSegment<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    text: jni::objects::JString<'local>,
    is_final: jni::sys::jboolean,
) {
    let Ok(rust_text) = env.get_string(&text) else {
        return;
    };
    let s: String = rust_text.into();
    if !s.trim().is_empty() {
        input_queue::global().push_transcript_event(input_queue::TranscriptEvent {
            text: s,
            is_final: is_final != 0,
        });
    }
}

/// Starts live on-device/system SpeechRecognizer via Android UI thread.
pub fn start_live_stt(app: &AndroidApp) {
    let vm_ptr = app.vm_as_ptr().cast::<jni::sys::JavaVM>();
    let act_ptr = app.activity_as_ptr().cast::<jni::sys::_jobject>();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return;
    }
    unsafe {
        if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
            if let Ok(mut env) = vm.attach_current_thread() {
                let _ = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
                    let activity = JObject::from_raw(act_ptr);
                    let _ = env.call_method(&activity, "startLiveSpeechRecognition", "()V", &[]);
                    clear_jni_exception(env);
                    std::mem::forget(activity);
                    Ok(())
                });
            }
        }
    }
}

/// Streams a 16kHz mono PCM16 LE chunk directly into Android's `SpeechRecognizer` pipe.
pub fn push_stt_pcm_chunk(app: &AndroidApp, pcm16_le: &[u8]) {
    if pcm16_le.is_empty() {
        return;
    }
    let vm_ptr = app.vm_as_ptr().cast::<jni::sys::JavaVM>();
    let act_ptr = app.activity_as_ptr().cast::<jni::sys::_jobject>();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return;
    }
    unsafe {
        if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
            if let Ok(mut env) = vm.attach_current_thread() {
                let _ = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
                    if let Ok(jbytes) = env.byte_array_from_slice(pcm16_le) {
                        let activity = JObject::from_raw(act_ptr);
                        let _ = env.call_method(
                            &activity,
                            "pushSpeechPcmChunk",
                            "([B)V",
                            &[jni::objects::JValue::Object(&jbytes)],
                        );
                        clear_jni_exception(env);
                        std::mem::forget(activity);
                    } else {
                        clear_jni_exception(env);
                    }
                    Ok(())
                });
            }
        }
    }
}

/// Stops live Android SpeechRecognizer.
pub fn stop_live_stt(app: &AndroidApp) {
    let vm_ptr = app.vm_as_ptr().cast::<jni::sys::JavaVM>();
    let act_ptr = app.activity_as_ptr().cast::<jni::sys::_jobject>();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return;
    }
    unsafe {
        if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
            if let Ok(mut env) = vm.attach_current_thread() {
                let _ = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
                    let activity = JObject::from_raw(act_ptr);
                    let _ = env.call_method(&activity, "stopLiveSpeechRecognition", "()V", &[]);
                    clear_jni_exception(env);
                    std::mem::forget(activity);
                    Ok(())
                });
            }
        }
    }
}

/// Copies plain text into the Android system clipboard via `ClipboardManager`.
pub fn copy_text_to_clipboard(app: &AndroidApp, text: &str) {
    let vm_ptr = app.vm_as_ptr().cast::<jni::sys::JavaVM>();
    let act_ptr = app.activity_as_ptr().cast::<jni::sys::_jobject>();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return;
    }
    unsafe {
        if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
            if let Ok(mut env) = vm.attach_current_thread() {
                let _ = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
                    if let Ok(jtext) = env.new_string(text) {
                        let activity = JObject::from_raw(act_ptr);
                        let _ = env.call_method(
                            &activity,
                            "copyTextToClipboard",
                            "(Ljava/lang/String;)V",
                            &[jni::objects::JValue::Object(&jtext)],
                        );
                        clear_jni_exception(env);
                        std::mem::forget(activity);
                    } else {
                        clear_jni_exception(env);
                    }
                    Ok(())
                });
            }
        }
    }
}

/// Invokes `NotaphileActivity.requestPickImage()` on the Android UI thread via JNI.
pub fn trigger_saf_image_picker(app: &AndroidApp) {
    let vm_ptr = app.vm_as_ptr().cast::<jni::sys::JavaVM>();
    let act_ptr = app.activity_as_ptr().cast::<jni::sys::_jobject>();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return;
    }
    unsafe {
        if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
            if let Ok(mut env) = vm.attach_current_thread() {
                let _ = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
                    let activity = JObject::from_raw(act_ptr);
                    let _ = env.call_method(&activity, "requestPickImage", "()V", &[]);
                    clear_jni_exception(env);
                    std::mem::forget(activity);
                    Ok(())
                });
            }
        }
    }
}

/// Checks `RECORD_AUDIO` permission and requests it from the user if missing.
pub fn ensure_audio_permission(app: &AndroidApp) -> bool {
    let vm_ptr = app.vm_as_ptr().cast::<jni::sys::JavaVM>();
    let act_ptr = app.activity_as_ptr().cast::<jni::sys::_jobject>();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return false;
    }
    unsafe {
        if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
            if let Ok(mut env) = vm.attach_current_thread() {
                let has_perm = env
                    .with_local_frame(16, |env| -> jni::errors::Result<bool> {
                        let activity = JObject::from_raw(act_ptr);
                        let has_perm = env
                            .call_method(&activity, "hasAudioPermission", "()Z", &[])
                            .and_then(|v| v.z())
                            .unwrap_or(false);
                        clear_jni_exception(env);
                        if !has_perm {
                            let _ =
                                env.call_method(&activity, "requestAudioPermission", "()V", &[]);
                            clear_jni_exception(env);
                        }
                        std::mem::forget(activity);
                        Ok(has_perm)
                    })
                    .unwrap_or(false);
                return has_perm;
            }
        }
    }
    false
}

#[no_mangle]
pub extern "system" fn Java_com_notaphile_app_NotaphileActivity_nativeOnPdfPicked<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    bytes: JByteArray<'local>,
    file_name: JString<'local>,
) {
    let Ok(raw_bytes) = env.convert_byte_array(bytes) else {
        return;
    };
    let name = env
        .get_string(&file_name)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "Imported.pdf".to_string());
    if !raw_bytes.is_empty() {
        input_queue::global().push_picked_pdf(PickedPdf {
            file_name: name,
            bytes: raw_bytes,
        });
    }
}

/// Launches the Android SAF document picker for PDF files.
pub fn trigger_saf_pdf_picker(app: &AndroidApp) {
    let vm_ptr = app.vm_as_ptr().cast::<jni::sys::JavaVM>();
    let act_ptr = app.activity_as_ptr().cast::<jni::sys::_jobject>();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return;
    }
    unsafe {
        if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
            if let Ok(mut env) = vm.attach_current_thread() {
                let _ = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
                    let activity = JObject::from_raw(act_ptr);
                    let _ = env.call_method(&activity, "requestPickPdf", "()V", &[]);
                    clear_jni_exception(env);
                    std::mem::forget(activity);
                    Ok(())
                });
            }
        }
    }
}

/// Saves an exported PDF or PNG byte buffer via Android SAF `CreateDocument`.
pub fn trigger_saf_export_save(
    app: &AndroidApp,
    suggested_name: &str,
    is_png: bool,
    bytes: &[u8],
) {
    let vm_ptr = app.vm_as_ptr().cast::<jni::sys::JavaVM>();
    let act_ptr = app.activity_as_ptr().cast::<jni::sys::_jobject>();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return;
    }
    unsafe {
        if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
            if let Ok(mut env) = vm.attach_current_thread() {
                let _ = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
                    let activity = JObject::from_raw(act_ptr);
                    if let (Ok(j_name), Ok(j_bytes)) = (
                        env.new_string(suggested_name),
                        env.byte_array_from_slice(bytes),
                    ) {
                        let j_bytes_obj = JObject::from(j_bytes);
                        let _ = env.call_method(
                            &activity,
                            "requestSaveExport",
                            "(Ljava/lang/String;Z[B)V",
                            &[
                                JValue::Object(&j_name),
                                JValue::Bool(u8::from(is_png)),
                                JValue::Object(&j_bytes_obj),
                            ],
                        );
                    }
                    clear_jni_exception(env);
                    std::mem::forget(activity);
                    Ok(())
                });
            }
        }
    }
}

/// Exports bytes into cache and opens the Android `ACTION_SEND` Share Sheet via `FileProvider`.
pub fn trigger_share_sheet(app: &AndroidApp, file_name: &str, mime_type: &str, bytes: &[u8]) {
    let vm_ptr = app.vm_as_ptr().cast::<jni::sys::JavaVM>();
    let act_ptr = app.activity_as_ptr().cast::<jni::sys::_jobject>();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return;
    }
    unsafe {
        if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
            if let Ok(mut env) = vm.attach_current_thread() {
                let _ = env.with_local_frame(16, |env| -> jni::errors::Result<()> {
                    let activity = JObject::from_raw(act_ptr);
                    if let (Ok(j_name), Ok(j_mime), Ok(j_bytes)) = (
                        env.new_string(file_name),
                        env.new_string(mime_type),
                        env.byte_array_from_slice(bytes),
                    ) {
                        let j_bytes_obj = JObject::from(j_bytes);
                        let _ = env.call_method(
                            &activity,
                            "shareExportedFile",
                            "(Ljava/lang/String;Ljava/lang/String;[B)V",
                            &[
                                JValue::Object(&j_name),
                                JValue::Object(&j_mime),
                                JValue::Object(&j_bytes_obj),
                            ],
                        );
                    }
                    clear_jni_exception(env);
                    std::mem::forget(activity);
                    Ok(())
                });
            }
        }
    }
}

/// Rasterizes page `page_index` of `file_path` using native Android `PdfRenderer` into RGBA8 bytes.
pub fn render_pdf_page_via_jni(
    app: &AndroidApp,
    file_path: &str,
    page_index: u32,
    width_px: u32,
    height_px: u32,
) -> Option<Vec<u8>> {
    let vm_ptr = app.vm_as_ptr().cast::<jni::sys::JavaVM>();
    let act_ptr = app.activity_as_ptr().cast::<jni::sys::_jobject>();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return None;
    }
    unsafe {
        let vm = JavaVM::from_raw(vm_ptr).ok()?;
        let mut env = vm.attach_current_thread().ok()?;
        env.with_local_frame(16, |env| -> jni::errors::Result<Option<Vec<u8>>> {
            let activity = JObject::from_raw(act_ptr);
            let res = (|| {
                let j_path = env.new_string(file_path).ok()?;
                let ret = env
                    .call_method(
                        &activity,
                        "renderPdfPageRgba",
                        "(Ljava/lang/String;III)[B",
                        &[
                            JValue::Object(&j_path),
                            JValue::Int(page_index as jint),
                            JValue::Int(width_px as jint),
                            JValue::Int(height_px as jint),
                        ],
                    )
                    .ok()?;
                let obj = ret.l().ok()?;
                if obj.is_null() {
                    return None;
                }
                let arr = JByteArray::from(obj);
                env.convert_byte_array(arr).ok()
            })();
            clear_jni_exception(env);
            std::mem::forget(activity);
            Ok(res)
        })
        .ok()
        .flatten()
    }
}
