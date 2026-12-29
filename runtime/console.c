#include <errno.h>
#include <stdint.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#include <windows.h>
#include <shellapi.h>
#endif

typedef struct NironText {
    uint64_t references;
    uint64_t length;
    unsigned char bytes[];
} NironText;

extern void niron_entry(void);

static void print_line(const unsigned char *bytes, size_t length) {
#ifdef _WIN32
    HANDLE output = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD mode, written;
    if (GetConsoleMode(output, &mode)) {
        if (length) {
            if (length > INT32_MAX) {
                fputs("Niron runtime error [R003]: text exceeds the console limit\n", stderr);
                exit(1);
            }
            int count = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, (const char *)bytes, (int)length, NULL, 0);
            wchar_t *wide = count ? malloc((size_t)count * sizeof(*wide)) : NULL;
            if (!wide || !MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, (const char *)bytes, (int)length, wide, count)) {
                free(wide);
                fputs("Niron runtime error [R003]: could not encode console output\n", stderr);
                exit(1);
            }
            int position = 0;
            while (position < count) {
                int chunk = count - position;
                if (chunk > 4096) {
                    chunk = 4096;
                    wchar_t end = wide[position + chunk - 1];
                    if (end >= 0xd800 && end <= 0xdbff) --chunk;
                }
                if (!WriteConsoleW(output, wide + position, (DWORD)chunk, &written, NULL) || !written) {
                    free(wide);
                    exit(1);
                }
                position += (int)written;
            }
            free(wide);
        }
        if (!WriteConsoleW(output, L"\r\n", 2, &written, NULL) || written != 2) exit(1);
        return;
    }
#endif
    if (fwrite(bytes, 1, length, stdout) != length || fputc('\n', stdout) == EOF || fflush(stdout) != 0) {
        exit(1);
    }
}

void niron_print_integer(int64_t value) {
    unsigned char buffer[20];
    size_t position = sizeof(buffer);
    uint64_t magnitude = value < 0 ? UINT64_C(0) - (uint64_t)value : (uint64_t)value;
    do {
        buffer[--position] = (unsigned char)('0' + magnitude % 10);
        magnitude /= 10;
    } while (magnitude);
    if (value < 0) buffer[--position] = '-';
    print_line(buffer + position, sizeof(buffer) - position);
}

void niron_print_boolean(int64_t value) {
    const char *text = value ? "true" : "false";
    print_line((const unsigned char *)text, strlen(text));
}

void niron_print_text(const NironText *text) {
    print_line(text->bytes, (size_t)text->length);
}

int64_t niron_text_equals(const NironText *left, const NironText *right) {
    return left->length == right->length && !memcmp(left->bytes, right->bytes, (size_t)left->length);
}

static _Noreturn void allocation_failed(void) {
    fputs("Niron runtime error [R004]: allocation failed or size limit exceeded\n", stderr);
    exit(1);
}

void niron_text_retain(NironText *text) {
    /* Inactive enum payloads contain null text handles. */
    if (!text || !text->references) return;
    if (text->references == UINT64_MAX) allocation_failed();
    ++text->references;
}

void niron_text_drop(NironText *text) {
    if (text && text->references && --text->references == 0) free(text);
}

NironText *niron_text_concat(const NironText *left, const NironText *right) {
    if (left->length > INT64_MAX - right->length) allocation_failed();
    uint64_t length = left->length + right->length;
    if (length > SIZE_MAX - sizeof(NironText)) allocation_failed();
    NironText *text = malloc(sizeof(*text) + (size_t)length);
    if (!text) allocation_failed();
    text->references = 1;
    text->length = length;
    memcpy(text->bytes, left->bytes, (size_t)left->length);
    memcpy(text->bytes + left->length, right->bytes, (size_t)right->length);
    return text;
}

int64_t niron_text_length(const NironText *text) {
    int64_t length = 0;
    // Text is UTF-8. Each code point starts with a byte other than a continuation byte.
    for (uint64_t i = 0; i < text->length; ++i)
        if ((text->bytes[i] & 0xc0) != 0x80) ++length;
    return length;
}

static _Noreturn void byte_index_error(void) {
    fputs("Niron runtime error [R010]: byte index out of bounds\n", stderr);
    exit(1);
}

int64_t niron_text_byte(const NironText *text, int64_t index) {
    if (index < 0 || (uint64_t)index >= text->length) byte_index_error();
    return text->bytes[index];
}

static NironText *new_text(size_t length) {
    if (length > SIZE_MAX - sizeof(NironText)) allocation_failed();
    NironText *text = malloc(sizeof(*text) + length);
    if (!text) allocation_failed();
    text->references = 1;
    text->length = length;
    return text;
}

NironText *niron_literal(const unsigned char *bytes, uint64_t length) {
    NironText *result = new_text((size_t)length);
    memcpy(result->bytes, bytes, result->length);
    return result;
}

NironText *niron_text_slice(const NironText *text, int64_t start, int64_t end) {
    if (start < 0 || end < start || (uint64_t)end > text->length) byte_index_error();
    if (((uint64_t)start < text->length && (text->bytes[start] & 0xc0) == 0x80) ||
        ((uint64_t)end < text->length && (text->bytes[end] & 0xc0) == 0x80)) {
        fputs("Niron runtime error [R011]: slice splits a UTF-8 character\n", stderr);
        exit(1);
    }
    NironText *result = new_text((size_t)(end - start));
    memcpy(result->bytes, text->bytes + start, result->length);
    return result;
}

static int argument_count;
#ifdef _WIN32
static wchar_t **arguments;
#else
static char **arguments;

#endif

// Keep the pending sequence across buffer chunks, including partial file reads.
typedef struct {
    unsigned remaining;
    unsigned char low;
    unsigned char high;
    int64_t start;
} Utf8State;

static int accept_utf8(Utf8State *state, unsigned char byte, int64_t offset) {
    if (state->remaining) {
        if (byte < state->low || byte > state->high) return 0;
        state->low = 0x80;
        state->high = 0xbf;
        --state->remaining;
        return 1;
    }
    if (byte < 0x80) return 1;
    state->start = offset;
    if (byte < 0xc2 || byte > 0xf4) return 0;
    state->remaining = byte < 0xe0 ? 1 : byte < 0xf0 ? 2 : 3;
    state->low = byte == 0xe0 ? 0xa0 : byte == 0xf0 ? 0x90 : 0x80;
    state->high = byte == 0xed ? 0x9f : byte == 0xf4 ? 0x8f : 0xbf;
    return 1;
}

static _Noreturn void argument_error(void) {
    fputs("Niron runtime error [R012]: invalid argument index or encoding\n", stderr);
    exit(1);
}

int64_t niron_argc(void) {
    return argument_count > 0 ? argument_count - 1 : 0;
}

NironText *niron_arg(int64_t index) {
    if (index < 0 || index >= niron_argc()) argument_error();
#ifdef _WIN32
    const wchar_t *arg = arguments[index + 1];
    int size = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, arg, -1, NULL, 0, NULL, NULL);
    if (!size) argument_error();
    NironText *result = new_text((size_t)size);
    if (!WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, arg, -1,
                             (char *)result->bytes, size, NULL, NULL)) argument_error();
    --result->length; // The UTF-16 conversion included the terminator.
#else
    const char *arg = arguments[index + 1];
    Utf8State state = {0};
    for (int64_t i = 0; arg[i]; ++i) {
        if (!accept_utf8(&state, (unsigned char)arg[i], i)) argument_error();
    }
    if (state.remaining) argument_error();
    NironText *result = new_text(strlen(arg));
    memcpy(result->bytes, arg, result->length);
#endif
    return result;
}

int64_t niron_text_bytes(const NironText *text) {
    return (int64_t)text->length;
}

#ifdef NIRON_PORTABLE_WINDOWS
/* UCRT exposes the common formatting entry point, not the legacy
 * _snprintf wrapper. Match the standard snprintf option used by UCRT. */
__declspec(dllimport) int __cdecl __stdio_common_vsprintf(
    unsigned long long options, char *buffer, size_t count,
    const char *format, _locale_t locale, va_list args);

static int niron_snprintf(char *buffer, size_t count, const char *format, ...) {
    va_list args;
    va_start(args, format);
    int result = __stdio_common_vsprintf(2ULL, buffer, count, format, NULL, args);
    va_end(args);
    return result;
}
#else
#define niron_snprintf snprintf
#endif

void niron_print_float(double value) {
    char bytes[64];
    int length = niron_snprintf(bytes, sizeof(bytes), "%.17g", value);
    if (length < 0 || (size_t)length >= sizeof(bytes)) exit(1);
    print_line((const unsigned char *)bytes, (size_t)length);
}

int64_t niron_float_to_integer(double value) {
    // The upper bound is exclusive: INT64_MAX rounds up to 2^63 as binary64.
    // Negating the range predicate also rejects NaN and both infinities.
    if (!(value >= -9223372036854775808.0 && value < 9223372036854775808.0)) {
        fputs("Niron runtime error [R009]: Float64 cannot be converted to Integer\n", stderr);
        exit(1);
    }
    return (int64_t)value;
}

void niron_assert(int64_t condition) {
    if (condition) return;
    fputs("Niron runtime error [R007]: assertion failed\n", stderr);
    exit(1);
}

typedef struct NironIntList {
    size_t length;
    size_t capacity;
    int64_t *values;
} NironIntList;

NironIntList *niron_list_new(void) {
    NironIntList *list = malloc(sizeof(*list));
    if (!list) allocation_failed();
    list->length = list->capacity = 0;
    list->values = NULL;
    return list;
}

void niron_list_drop(NironIntList *list) {
    if (!list) return;
    free(list->values);
    free(list);
}

void niron_list_push(NironIntList *list, int64_t value) {
    if (list->length == list->capacity) {
        if (list->capacity > SIZE_MAX / sizeof(*list->values) / 2) allocation_failed();
        size_t capacity = list->capacity ? list->capacity * 2 : 8;
        int64_t *values = realloc(list->values, capacity * sizeof(*values));
        if (!values) allocation_failed();
        list->capacity = capacity;
        list->values = values;
    }
    list->values[list->length++] = value;
}

static _Noreturn void list_index_error(void) {
    fputs("Niron runtime error [R008]: IntList index out of bounds\n", stderr);
    exit(1);
}

int64_t niron_list_pop(NironIntList *list) {
    if (!list->length) list_index_error();
    return list->values[--list->length];
}

int64_t niron_list_get(const NironIntList *list, int64_t index) {
    if (index < 0 || (uint64_t)index >= list->length) list_index_error();
    return list->values[index];
}

void niron_list_set(NironIntList *list, int64_t index, int64_t value) {
    if (index < 0 || (uint64_t)index >= list->length) list_index_error();
    list->values[index] = value;
}

NironIntList *niron_list_slice(const NironIntList *list, int64_t start, int64_t end) {
    if (start < 0 || end < start || (uint64_t)end > list->length) list_index_error();
    NironIntList *result = niron_list_new();
    size_t count = (size_t)(end - start);
    if (count) {
        // The source already holds at least this many elements.
        size_t bytes = count * sizeof(*result->values);
        result->values = malloc(bytes);
        if (!result->values) allocation_failed();
        memcpy(result->values, list->values + start, bytes);
        result->length = result->capacity = count;
    }
    return result;
}

int64_t niron_list_length(const NironIntList *list) {
    return (int64_t)list->length;
}

/* A local owner of a growable byte stack. Chunks avoid a fixed tape size or
 * integer-sized total count. No pointer is exposed to Niron source code. */
typedef struct NironBufferChunk {
    struct NironBufferChunk *previous;
    struct NironBufferChunk *next;
    size_t used;
    unsigned char bytes[256];
} NironBufferChunk;

typedef struct NironBuffer {
    NironBufferChunk *top;
    NironBufferChunk *bottom;
    NironBufferChunk *cursor;
    uint64_t cursor_start;
} NironBuffer;

NironBuffer *niron_buffer_new(void) {
    NironBuffer *buffer = malloc(sizeof(*buffer));
    if (!buffer) allocation_failed();
    *buffer = (NironBuffer){0};
    return buffer;
}

static void check_byte(int64_t value) {
    if (value < 0 || value > 255) {
        fputs("Niron runtime error [R006]: buffer byte must be between 0 and 255\n", stderr);
        exit(1);
    }
}

void niron_buffer_push(NironBuffer *buffer, int64_t value) {
    check_byte(value);
    NironBufferChunk *chunk = buffer->top;
    if (!chunk || chunk->used == sizeof(chunk->bytes)) {
        NironBufferChunk *next = malloc(sizeof(*next));
        if (!next) allocation_failed();
        next->previous = chunk;
        next->next = NULL;
        if (chunk) chunk->next = next;
        else buffer->bottom = next;
        next->used = 0;
        buffer->top = next;
        chunk = next;
    }
    chunk->bytes[chunk->used++] = (unsigned char)value;
}

int64_t niron_buffer_pop(NironBuffer *buffer) {
    NironBufferChunk *chunk = buffer->top;
    if (!chunk) {
        fputs("Niron runtime error [R005]: cannot pop an empty buffer\n", stderr);
        exit(1);
    }
    int64_t value = chunk->bytes[--chunk->used];
    if (!chunk->used) {
        buffer->top = chunk->previous;
        if (buffer->top) buffer->top->next = NULL;
        else buffer->bottom = NULL;
        if (buffer->cursor == chunk) {
            buffer->cursor = buffer->top;
            if (buffer->cursor) buffer->cursor_start -= buffer->cursor->used;
        }
        free(chunk);
    }
    return value;
}

// Sequential scans stay linear, including across partially filled file chunks.
static unsigned char *buffer_at(NironBuffer *buffer, int64_t index) {
    if (index < 0 || !buffer->bottom) byte_index_error();
    uint64_t position = (uint64_t)index;
    if (!buffer->cursor) {
        buffer->cursor = buffer->bottom;
        buffer->cursor_start = 0;
    }
    while (position < buffer->cursor_start) {
        buffer->cursor = buffer->cursor->previous;
        buffer->cursor_start -= buffer->cursor->used;
    }
    while (position - buffer->cursor_start >= buffer->cursor->used) {
        if (!buffer->cursor->next) byte_index_error();
        buffer->cursor_start += buffer->cursor->used;
        buffer->cursor = buffer->cursor->next;
    }
    return &buffer->cursor->bytes[position - buffer->cursor_start];
}

int64_t niron_buffer_get(NironBuffer *buffer, int64_t index) {
    return *buffer_at(buffer, index);
}

void niron_buffer_set(NironBuffer *buffer, int64_t index, int64_t value) {
    unsigned char *byte = buffer_at(buffer, index);
    check_byte(value);
    *byte = (unsigned char)value;
}

NironBuffer *niron_buffer_slice(NironBuffer *buffer, int64_t start, int64_t end) {
    if (start < 0 || end < start) byte_index_error();
    // Validate even empty ranges without scanning the entire buffer for its length.
    if (end > 0) buffer_at(buffer, end - 1);
    NironBuffer *result = niron_buffer_new();
    for (int64_t index = start; index < end; ++index)
        niron_buffer_push(result, *buffer_at(buffer, index));
    return result;
}

int64_t niron_buffer_empty(const NironBuffer *buffer) {
    return buffer->top == NULL;
}

static void free_buffer_chunks(NironBufferChunk *chunk) {
    while (chunk) {
        NironBufferChunk *previous = chunk->previous;
        free(chunk);
        chunk = previous;
    }
}

int64_t niron_buffer_length(const NironBuffer *buffer) {
    int64_t count = 0;
    for (const NironBufferChunk *chunk = buffer->top; chunk; chunk = chunk->previous)
        count += (int64_t)chunk->used;
    return count;
}

int64_t niron_utf8_error(const NironBuffer *buffer) {
    Utf8State state = {0};
    int64_t offset = 0;
    for (const NironBufferChunk *c = buffer->bottom; c; c = c->next) {
        for (size_t i = 0; i < c->used; ++i) {
            if (!accept_utf8(&state, c->bytes[i], offset++)) return state.start;
        }
    }
    return state.remaining ? state.start : -1;
}

NironText *niron_utf8_decode(const NironBuffer *buffer) {
    if (niron_utf8_error(buffer) >= 0) {
        fputs("Niron runtime error [R013]: invalid UTF-8 in Buffer\n", stderr);
        exit(1);
    }
    NironText *text = new_text((size_t)niron_buffer_length(buffer));
    size_t offset = 0;
    for (const NironBufferChunk *c = buffer->bottom; c; c = c->next) {
        memcpy(text->bytes + offset, c->bytes, c->used);
        offset += c->used;
    }
    return text;
}

NironBuffer *niron_utf8_encode(const NironText *text) {
    NironBuffer *buffer = niron_buffer_new();
    for (uint64_t i = 0; i < text->length; ++i) niron_buffer_push(buffer, text->bytes[i]);
    return buffer;
}

void niron_buffer_drop(NironBuffer *buffer) {
    if (!buffer) return;
    free_buffer_chunks(buffer->top);
    free(buffer);
}

// Keep the discriminants in sync with the compiler's FileStatus.
typedef enum {
    FILE_OK = 0,
    FILE_NOT_FOUND = 1,
    FILE_PERMISSION_DENIED = 2,
    FILE_INVALID_PATH = 3,
    FILE_IO_ERROR = 4
} NironFileStatus;

void niron_print_file_status(int64_t status) {
    static const char *names[] = { "ok", "not_found", "permission_denied", "invalid_path", "io_error" };
    const char *name = names[status];
    print_line((const unsigned char *)name, strlen(name));
}

static NironFileStatus open_error(int error) {
    switch (error) {
        case ENOENT:
        case ENOTDIR: return FILE_NOT_FOUND;
        case EACCES:
        case EPERM:
        case EROFS: return FILE_PERMISSION_DENIED;
        case EINVAL:
        case ENAMETOOLONG: return FILE_INVALID_PATH;
        default: return FILE_IO_ERROR;
    }
}

static FILE *open_binary(const NironText *path, int write, NironFileStatus *status) {
    uint64_t length = path->length;
    if (!length || length >= INT32_MAX || memchr(path->bytes, 0, (size_t)length)) {
        *status = FILE_INVALID_PATH;
        return NULL;
    }

#ifdef _WIN32
    int units = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS,
                                   (const char *)path->bytes, (int)length, NULL, 0);
    if (!units) {
        *status = FILE_INVALID_PATH;
        return NULL;
    }
    wchar_t *name = malloc(((size_t)units + 1) * sizeof(*name));
    if (!name) {
        *status = FILE_IO_ERROR;
        return NULL;
    }
    if (!MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS,
                             (const char *)path->bytes, (int)length, name, units)) {
        free(name);
        *status = FILE_INVALID_PATH;
        return NULL;
    }
    name[units] = L'\0';
    FILE *file = _wfopen(name, write ? L"wb" : L"rb");
#else
    char *name = malloc((size_t)length + 1);
    if (!name) {
        *status = FILE_IO_ERROR;
        return NULL;
    }
    memcpy(name, path->bytes, (size_t)length);
    name[length] = '\0';
    FILE *file = fopen(name, write ? "wb" : "rb");
#endif
    *status = file ? FILE_OK : open_error(errno);
    free(name);
    return file;
}

typedef struct NironFile {
    FILE *stream;
    int writing;
} NironFile;

NironFile *niron_file_new(void) {
    NironFile *handle = malloc(sizeof(*handle));
    if (!handle) allocation_failed();
    *handle = (NironFile){0};
    return handle;
}

static NironFileStatus file_open(NironFile *handle, const NironText *path, int writing) {
    if (!handle || handle->stream) return FILE_IO_ERROR;
    NironFileStatus status;
    handle->stream = open_binary(path, writing, &status);
    if (handle->stream) handle->writing = writing;
    return status;
}

int64_t niron_file_open_read(NironFile *handle, const NironText *path) {
    return file_open(handle, path, 0);
}

int64_t niron_file_open_write(NironFile *handle, const NironText *path) {
    return file_open(handle, path, 1);
}

int64_t niron_file_close(NironFile *handle) {
    if (!handle || !handle->stream) return FILE_IO_ERROR;
    FILE *stream = handle->stream;
    // fclose consumes the stream even if a buffered write fails.
    handle->stream = NULL;
    return fclose(stream) ? FILE_IO_ERROR : FILE_OK;
}

void niron_file_drop(NironFile *handle) {
    if (!handle) return;
    if (handle->stream) niron_file_close(handle);
    free(handle);
}

static NironFileStatus read_buffer(FILE *file, NironBuffer *buffer, uint64_t remaining,
                                   int close_after) {
    NironFileStatus status = FILE_OK;
    // Keep partial reads separate so the destination is unchanged on failure.
    NironBufferChunk *top = NULL;
    NironBufferChunk *bottom = NULL;
    unsigned char bytes[sizeof(top->bytes)];
    while (remaining) {
        size_t request = remaining < sizeof(bytes) ? (size_t)remaining : sizeof(bytes);
        size_t size = fread(bytes, 1, request, file);
        if (!size) break;
        remaining -= size;
        NironBufferChunk *chunk = malloc(sizeof(*chunk));
        if (!chunk) {
            status = FILE_IO_ERROR;
            break;
        }
        chunk->previous = top;
        chunk->next = NULL;
        if (top) top->next = chunk;
        chunk->used = size;
        memcpy(chunk->bytes, bytes, size);
        if (!bottom) bottom = chunk;
        top = chunk;
    }
    if (ferror(file)) status = FILE_IO_ERROR;
    if (close_after && fclose(file)) status = FILE_IO_ERROR;

    if (status != FILE_OK) {
        free_buffer_chunks(top);
    } else if (bottom) {
        bottom->previous = buffer->top;
        if (buffer->top) buffer->top->next = bottom;
        else buffer->bottom = bottom;
        buffer->top = top;
    }
    return status;
}

static NironFileStatus write_buffer(FILE *file, const NironBuffer *buffer) {
    for (const NironBufferChunk *chunk = buffer->bottom; chunk; chunk = chunk->next) {
        if (fwrite(chunk->bytes, 1, chunk->used, file) != chunk->used) return FILE_IO_ERROR;
    }
    return ferror(file) ? FILE_IO_ERROR : FILE_OK;
}

int64_t niron_file_read_chunk(NironFile *handle, NironBuffer *buffer, int64_t limit) {
    if (!handle || !handle->stream || handle->writing || limit <= 0) return FILE_IO_ERROR;
    return read_buffer(handle->stream, buffer, (uint64_t)limit, 0);
}

int64_t niron_file_write_chunk(NironFile *handle, NironBuffer *buffer) {
    if (!handle || !handle->stream || !handle->writing) return FILE_IO_ERROR;
    return write_buffer(handle->stream, buffer);
}

int64_t niron_file_read(const NironText *path, NironBuffer *buffer) {
    NironFileStatus status;
    FILE *file = open_binary(path, 0, &status);
    if (!file) return status;
    return read_buffer(file, buffer, UINT64_MAX, 1);
}

int64_t niron_file_write(const NironText *path, NironBuffer *buffer) {
    NironFileStatus status;
    FILE *file = open_binary(path, 1, &status);
    if (!file) return status;
    status = write_buffer(file, buffer);
    return fclose(file) ? FILE_IO_ERROR : status;
}

static _Noreturn void overflow(void) {
    fputs("Niron runtime error [R001]: integer overflow\n", stderr);
    exit(1);
}

static void check_divisor(int64_t left, int64_t right) {
    if (right == 0) {
        fputs("Niron runtime error [R002]: division by zero\n", stderr);
        exit(1);
    }
    if (left == INT64_MIN && right == -1) overflow();
}

int64_t niron_add(int64_t left, int64_t right) {
    int64_t result;
    if (__builtin_add_overflow(left, right, &result)) overflow();
    return result;
}

int64_t niron_sub(int64_t left, int64_t right) {
    int64_t result;
    if (__builtin_sub_overflow(left, right, &result)) overflow();
    return result;
}

int64_t niron_mul(int64_t left, int64_t right) {
    int64_t result;
    if (__builtin_mul_overflow(left, right, &result)) overflow();
    return result;
}

int64_t niron_div(int64_t left, int64_t right) {
    check_divisor(left, right);
    return left / right;
}

int64_t niron_rem(int64_t left, int64_t right) {
    check_divisor(left, right);
    return left % right;
}

int64_t niron_neg(int64_t value) {
    return niron_sub(0, value);
}

#ifndef NIRON_LIBRARY
#ifdef NIRON_PORTABLE_WINDOWS
void niron_start(void) {
#elif defined(_WIN32)
int main(void) {
#else
int main(int argc, char **argv) {
#endif
#ifdef _WIN32
    _setmode(_fileno(stdout), _O_BINARY);
    arguments = CommandLineToArgvW(GetCommandLineW(), &argument_count);
    if (!arguments) argument_error();
#else
    arguments = argv;
    argument_count = argc;
#endif
    niron_entry();
#ifdef _WIN32
    LocalFree(arguments);
#endif
#ifdef NIRON_PORTABLE_WINDOWS
    exit(0);
#else
    return 0;
#endif
}
#endif
