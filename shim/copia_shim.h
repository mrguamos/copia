#ifndef COPIA_SHIM_H
#define COPIA_SHIM_H

#include <stdbool.h>
#include <stdint.h>

enum {
    CP_NONE = 0,
    CP_TEXT = 1,
    CP_URL = 2,
    CP_IMAGE = 3,
    CP_FILES = 4,
    CP_CONCEALED = 5,
};

typedef struct {
    int32_t kind;
    uint8_t *text;
    int32_t text_len;
    uint8_t *png;
    int32_t png_len;
    uint8_t *thumb;
    int32_t thumb_len;
    char source[256];
} cp_clip;

int64_t cp_change_count(void);
void cp_read(cp_clip *out);
void cp_clip_free(cp_clip *clip);
int32_t cp_write_text(const uint8_t *text, int32_t len);
int32_t cp_write_png(const uint8_t *png, int32_t len);
int32_t cp_write_files(const uint8_t *paths, int32_t len);

int32_t cp_frontmost_pid(void);
bool cp_accessibility_trusted(bool prompt);
void cp_paste_into(int32_t pid);

void cp_authenticate(void (*done)(bool ok));
int32_t cp_keychain_key(uint8_t *out, int32_t len);

double cp_idle_seconds(void);
void cp_watch_lock_events(void (*on_lock)(void));
typedef struct {
    uint32_t key_code;
    uint32_t modifiers;
    char label[64];
} cp_shortcut;

int32_t cp_register_hotkey(uint32_t key_code, uint32_t modifiers, void (*on_press)(void));
void cp_unregister_hotkey(void);
void cp_record_shortcut(void);
void cp_cancel_recording(void);
int32_t cp_take_recorded(cp_shortcut *out);

void cp_status_item_install(void (*on_click)(void));
void cp_present_popup(void *ns_view, bool under_status_item);
void cp_hide_app(void);

int32_t cp_login_item_status(void);
int32_t cp_login_item_set(bool enabled);
void cp_login_item_open_settings(void);

#endif
