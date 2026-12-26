/* Minimal PipeWire real-time capture bridge calling Rust `tonus_pw_on_samples` directly
 * on the PipeWire data-loop thread (zero heap allocations, zero locks on RT callback). */

#define _GNU_SOURCE
#include <pipewire/pipewire.h>
#include <spa/param/audio/format-utils.h>
#include <spa/utils/result.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef void (*tonus_pw_sample_cb)(const float *samples, size_t n_frames, uint32_t sample_rate, void *user_data);

struct tonus_pw_handle {
    struct pw_thread_loop *loop;
    struct pw_stream *stream;
    tonus_pw_sample_cb cb;
    void *user_data;
    _Atomic uint32_t sample_rate;
    _Atomic int active;
};

static void on_process(void *userdata) {
    struct tonus_pw_handle *h = (struct tonus_pw_handle *)userdata;
    struct pw_buffer *b = pw_stream_dequeue_buffer(h->stream);
    if (!b) return;
    struct spa_buffer *buf = b->buffer;
    if (buf && buf->n_datas > 0 && buf->datas[0].data != NULL && buf->datas[0].chunk != NULL && buf->datas[0].chunk->size >= sizeof(float)) {
        const float *samples = (const float *)buf->datas[0].data;
        size_t n = buf->datas[0].chunk->size / sizeof(float);
        uint32_t sr = atomic_load_explicit(&h->sample_rate, memory_order_relaxed);
        if (h->cb && atomic_load_explicit(&h->active, memory_order_relaxed)) {
            h->cb(samples, n, sr, h->user_data);
        }
    }
    pw_stream_queue_buffer(h->stream, b);
}

static void on_param_changed(void *userdata, uint32_t id, const struct spa_pod *param) {
    struct tonus_pw_handle *h = (struct tonus_pw_handle *)userdata;
    if (!param || id != SPA_PARAM_Format) return;
    struct spa_audio_info info;
    if (spa_format_parse(param, &info.media_type, &info.media_subtype) < 0) return;
    if (info.media_type != SPA_MEDIA_TYPE_audio || info.media_subtype != SPA_MEDIA_SUBTYPE_raw) return;
    if (spa_format_audio_raw_parse(param, &info.info.raw) < 0) return;
    if (info.info.raw.rate > 0) {
        atomic_store_explicit(&h->sample_rate, info.info.raw.rate, memory_order_relaxed);
    }
}

static const struct pw_stream_events stream_events = {
    PW_VERSION_STREAM_EVENTS,
    .param_changed = on_param_changed,
    .process = on_process,
};

struct tonus_pw_handle *tonus_pw_start(tonus_pw_sample_cb cb, void *user_data) {
    pw_init(NULL, NULL);
    struct tonus_pw_handle *h = (struct tonus_pw_handle *)calloc(1, sizeof(struct tonus_pw_handle));
    if (!h) return NULL;
    h->cb = cb;
    h->user_data = user_data;
    atomic_init(&h->sample_rate, 48000);
    atomic_init(&h->active, 1);

    h->loop = pw_thread_loop_new("tonus-pipewire-rt", NULL);
    if (!h->loop) {
        free(h);
        return NULL;
    }

    struct pw_properties *props = pw_properties_new(
        PW_KEY_MEDIA_TYPE, "Audio",
        PW_KEY_MEDIA_CATEGORY, "Capture",
        PW_KEY_MEDIA_ROLE, "Music",
        PW_KEY_APP_NAME, "Tonus",
        PW_KEY_NODE_NAME, "tonus-capture",
        NULL
    );

    h->stream = pw_stream_new_simple(
        pw_thread_loop_get_loop(h->loop),
        "tonus-input",
        props,
        &stream_events,
        h
    );
    if (!h->stream) {
        pw_thread_loop_destroy(h->loop);
        free(h);
        return NULL;
    }

    uint8_t buffer[1024];
    struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buffer, sizeof(buffer));
    struct spa_audio_info_raw raw_info = {
        .format = SPA_AUDIO_FORMAT_F32,
        .rate = 48000,
        .channels = 1,
    };
    const struct spa_pod *params[1];
    params[0] = spa_format_audio_raw_build(&b, SPA_PARAM_EnumFormat, &raw_info);

    if (pw_stream_connect(
            h->stream,
            PW_DIRECTION_INPUT,
            PW_ID_ANY,
            (enum pw_stream_flags)(PW_STREAM_FLAG_AUTOCONNECT | PW_STREAM_FLAG_MAP_BUFFERS | PW_STREAM_FLAG_RT_PROCESS),
            params, 1) < 0) {
        pw_stream_destroy(h->stream);
        pw_thread_loop_destroy(h->loop);
        free(h);
        return NULL;
    }

    if (pw_thread_loop_start(h->loop) < 0) {
        pw_stream_destroy(h->stream);
        pw_thread_loop_destroy(h->loop);
        free(h);
        return NULL;
    }
    return h;
}

void tonus_pw_stop(struct tonus_pw_handle *h) {
    if (!h) return;
    atomic_store_explicit(&h->active, 0, memory_order_release);
    if (h->loop) pw_thread_loop_stop(h->loop);
    if (h->stream) pw_stream_destroy(h->stream);
    if (h->loop) pw_thread_loop_destroy(h->loop);
    free(h);
}

typedef void (*tonus_pw_render_cb)(float *samples, size_t n_frames, uint32_t sample_rate, void *user_data);

struct tonus_pw_out_handle {
    struct pw_thread_loop *loop;
    struct pw_stream *stream;
    tonus_pw_render_cb cb;
    void *user_data;
    _Atomic uint32_t sample_rate;
    _Atomic int active;
    _Atomic int has_error;
    _Atomic uint64_t render_callbacks;
};

static void on_out_process(void *userdata) {
    struct tonus_pw_out_handle *h = (struct tonus_pw_out_handle *)userdata;
    struct pw_buffer *b = pw_stream_dequeue_buffer(h->stream);
    if (!b) return;
    struct spa_buffer *buf = b->buffer;
    if (buf && buf->n_datas > 0 && buf->datas[0].data != NULL && buf->datas[0].chunk != NULL) {
        size_t max_bytes = buf->datas[0].maxsize;
        size_t n = max_bytes / sizeof(float);
        float *out = (float *)buf->datas[0].data;
        if (n > 0) {
            uint32_t sr = atomic_load_explicit(&h->sample_rate, memory_order_relaxed);
            if (h->cb && atomic_load_explicit(&h->active, memory_order_relaxed)) {
                h->cb(out, n, sr, h->user_data);
            } else {
                memset(out, 0, n * sizeof(float));
            }
            buf->datas[0].chunk->offset = 0;
            buf->datas[0].chunk->stride = sizeof(float);
            buf->datas[0].chunk->size = (uint32_t)(n * sizeof(float));
        }
    }
    atomic_fetch_add_explicit(&h->render_callbacks, 1, memory_order_release);
    pw_stream_queue_buffer(h->stream, b);
}

static void on_out_param_changed(void *userdata, uint32_t id, const struct spa_pod *param) {
    struct tonus_pw_out_handle *h = (struct tonus_pw_out_handle *)userdata;
    if (!param || id != SPA_PARAM_Format) return;
    struct spa_audio_info info;
    if (spa_format_parse(param, &info.media_type, &info.media_subtype) < 0) return;
    if (info.media_type != SPA_MEDIA_TYPE_audio || info.media_subtype != SPA_MEDIA_SUBTYPE_raw) return;
    if (spa_format_audio_raw_parse(param, &info.info.raw) < 0) return;
    if (info.info.raw.rate > 0) {
        atomic_store_explicit(&h->sample_rate, info.info.raw.rate, memory_order_relaxed);
    }
}

static void on_out_state_changed(
    void *userdata,
    enum pw_stream_state old_state,
    enum pw_stream_state new_state,
    const char *error) {
    (void)old_state;
    (void)error;
    struct tonus_pw_out_handle *h = (struct tonus_pw_out_handle *)userdata;
    if (!h) return;
    if (new_state == PW_STREAM_STATE_ERROR) {
        atomic_store_explicit(&h->has_error, 1, memory_order_release);
    } else if (new_state == PW_STREAM_STATE_UNCONNECTED && atomic_load_explicit(&h->active, memory_order_acquire)) {
        atomic_store_explicit(&h->has_error, 1, memory_order_release);
    }
}

static const struct pw_stream_events out_stream_events = {
    PW_VERSION_STREAM_EVENTS,
    .state_changed = on_out_state_changed,
    .param_changed = on_out_param_changed,
    .process = on_out_process,
};

struct tonus_pw_out_handle *tonus_pw_start_output(tonus_pw_render_cb cb, void *user_data) {
    pw_init(NULL, NULL);
    struct tonus_pw_out_handle *h = (struct tonus_pw_out_handle *)calloc(1, sizeof(struct tonus_pw_out_handle));
    if (!h) return NULL;
    h->cb = cb;
    h->user_data = user_data;
    atomic_init(&h->sample_rate, 48000);
    atomic_init(&h->active, 1);
    atomic_init(&h->has_error, 0);
    atomic_init(&h->render_callbacks, 0);

    h->loop = pw_thread_loop_new("tonus-pipewire-out", NULL);
    if (!h->loop) {
        free(h);
        return NULL;
    }

    struct pw_properties *props = pw_properties_new(
        PW_KEY_MEDIA_TYPE, "Audio",
        PW_KEY_MEDIA_CATEGORY, "Playback",
        PW_KEY_MEDIA_ROLE, "Music",
        PW_KEY_APP_NAME, "Tonus",
        PW_KEY_NODE_NAME, "tonus-output",
        NULL
    );

    h->stream = pw_stream_new_simple(
        pw_thread_loop_get_loop(h->loop),
        "tonus-output",
        props,
        &out_stream_events,
        h
    );
    if (!h->stream) {
        pw_thread_loop_destroy(h->loop);
        free(h);
        return NULL;
    }

    uint8_t buffer[1024];
    struct spa_pod_builder b = SPA_POD_BUILDER_INIT(buffer, sizeof(buffer));
    struct spa_audio_info_raw raw_info = {
        .format = SPA_AUDIO_FORMAT_F32,
        .rate = 48000,
        .channels = 1,
    };
    const struct spa_pod *params[1];
    params[0] = spa_format_audio_raw_build(&b, SPA_PARAM_EnumFormat, &raw_info);

    if (pw_stream_connect(
            h->stream,
            PW_DIRECTION_OUTPUT,
            PW_ID_ANY,
            (enum pw_stream_flags)(PW_STREAM_FLAG_AUTOCONNECT | PW_STREAM_FLAG_MAP_BUFFERS | PW_STREAM_FLAG_RT_PROCESS),
            params, 1) < 0) {
        pw_stream_destroy(h->stream);
        pw_thread_loop_destroy(h->loop);
        free(h);
        return NULL;
    }

    if (pw_thread_loop_start(h->loop) < 0) {
        pw_stream_destroy(h->stream);
        pw_thread_loop_destroy(h->loop);
        free(h);
        return NULL;
    }
    return h;
}

int tonus_pw_output_has_error(struct tonus_pw_out_handle *h) {
    if (!h) return 1;
    return atomic_load_explicit(&h->has_error, memory_order_acquire);
}

uint64_t tonus_pw_output_render_count(struct tonus_pw_out_handle *h) {
    if (!h) return 0;
    return atomic_load_explicit(&h->render_callbacks, memory_order_acquire);
}

void tonus_pw_stop_output(struct tonus_pw_out_handle *h) {
    if (!h) return;
    atomic_store_explicit(&h->active, 0, memory_order_release);
    if (h->loop) pw_thread_loop_stop(h->loop);
    if (h->stream) pw_stream_destroy(h->stream);
    if (h->loop) pw_thread_loop_destroy(h->loop);
    free(h);
}
