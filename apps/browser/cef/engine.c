// The one C file that knows Chromium (M&P Browser plan, step 1): the system's CEF
// (Arch's `cef`, /usr/lib/cef) through its C API, one browser drawn off screen. It is
// half of the engine seam; `src/engine.rs` is the other half. Nothing else in the app
// knows the engine, so Servo or Ladybird can replace these two files later.
//
// Proven first in ~/Code/browser-bakeoff/cef-socket/host2.c (2026-11-12..20). Traps
// (memory `reference_cef_c_api_host_traps`): `cef_api_hash` first in every process;
// Chromium overwrites argv + environ for its process title, so every string we keep
// is our own copy; the browser is made in `on_context_initialized`.
//
// Threads: every engine call and callback below runs on the program's main thread
// (the external message pump: `engine_work` from the iced loop), except
// `on_schedule_message_pump_work`, which CEF calls from any thread.
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <string.h>
#include "include/cef_api_hash.h"
#include "include/capi/cef_app_capi.h"
#include "include/capi/cef_browser_capi.h"
#include "include/capi/cef_browser_process_handler_capi.h"
#include "include/capi/cef_client_capi.h"
#include "include/capi/cef_command_line_capi.h"
#include "include/capi/cef_display_handler_capi.h"
#include "include/capi/cef_life_span_handler_capi.h"
#include "include/capi/cef_render_handler_capi.h"
#include "include/capi/cef_devtools_message_observer_capi.h"
#include "include/capi/cef_registration_capi.h"

// Answered by src/engine.rs.
extern void mp_scroll(double y, double full);
extern void mp_pump(int64_t delay_ms);
extern void mp_paint(int popup, const void *pixels, int width, int height, const cef_rect_t *rects, size_t count);
extern void mp_popup(int show, int x, int y, int width, int height);
extern void mp_text(int kind, const char *utf8);  // 0 title, 1 address
extern void mp_cursor(int shape);
extern void mp_view(int *width, int *height, float *scale);

// Our objects live as long as the program: reference counts are not kept.
static void CEF_CALLBACK add_ref(cef_base_ref_counted_t *self) { (void)self; }
static int CEF_CALLBACK release(cef_base_ref_counted_t *self) { (void)self; return 1; }
static int CEF_CALLBACK one_ref(cef_base_ref_counted_t *self) { (void)self; return 1; }
static void base(cef_base_ref_counted_t *b, size_t size) {
    b->size = size; b->add_ref = add_ref; b->release = release;
    b->has_one_ref = one_ref; b->has_at_least_one_ref = one_ref;
}
static void set(cef_string_t *out, const char *s) { cef_string_utf8_to_utf16(s, strlen(s), out); }

static cef_app_t app;
static cef_browser_process_handler_t process;
static cef_client_t client;
static cef_render_handler_t render;
static cef_display_handler_t display;
static cef_life_span_handler_t life;
static cef_browser_t *browser;
static cef_browser_host_t *host;
static char *first_url, *addons;
static int dark, rate;
static uint32_t ground;

// ---- what the page tells us ---------------------------------------------------------
static void send_text(int kind, const cef_string_t *s) {
    cef_string_utf8_t t = {0};
    if (s) cef_string_utf16_to_utf8(s->str, s->length, &t);
    mp_text(kind, t.str ? t.str : "");
    cef_string_utf8_clear(&t);
}
static void CEF_CALLBACK view_rect(cef_render_handler_t *self, cef_browser_t *b, cef_rect_t *r) {
    (void)self; (void)b;
    float scale;
    r->x = 0; r->y = 0;
    mp_view(&r->width, &r->height, &scale);
}
static int CEF_CALLBACK screen_info(cef_render_handler_t *self, cef_browser_t *b, cef_screen_info_t *info) {
    (void)self; (void)b;
    int w, h;
    mp_view(&w, &h, &info->device_scale_factor);
    return 1;
}
static void CEF_CALLBACK popup_show(cef_render_handler_t *self, cef_browser_t *b, int show) {
    (void)self; (void)b;
    if (!show) {
        mp_popup(0, 0, 0, 0, 0);
        host->invalidate(host, PET_VIEW);  // the page under the list draws again
    }
}
static void CEF_CALLBACK popup_size(cef_render_handler_t *self, cef_browser_t *b, const cef_rect_t *r) {
    (void)self; (void)b;
    mp_popup(1, r->x, r->y, r->width, r->height);
}
static void CEF_CALLBACK paint(cef_render_handler_t *self, cef_browser_t *b, cef_paint_element_type_t type,
                               size_t count, cef_rect_t const *rects, const void *pixels, int width, int height) {
    (void)self; (void)b;
    mp_paint(type == PET_POPUP, pixels, width, height, rects, count);
}
static void CEF_CALLBACK title(cef_display_handler_t *self, cef_browser_t *b, const cef_string_t *t) {
    (void)self; (void)b;
    send_text(0, t);
}
static void CEF_CALLBACK address(cef_display_handler_t *self, cef_browser_t *b, cef_frame_t *f, const cef_string_t *url) {
    (void)self; (void)b;
    if (f->is_main(f)) send_text(1, url);
}
// The engine's pointer shapes, cut to the ones the app can show (src/engine.rs `Cursor`).
static int CEF_CALLBACK cursor(cef_display_handler_t *self, cef_browser_t *b, cef_cursor_handle_t h,
                               cef_cursor_type_t type, const cef_cursor_info_t *custom) {
    (void)self; (void)b; (void)h; (void)custom;
    int shape = 0;
    switch (type) {
    case CT_HAND: shape = 1; break;
    case CT_IBEAM: case CT_VERTICALTEXT: shape = 2; break;
    case CT_CROSS: case CT_CELL: shape = 3; break;
    case CT_WAIT: case CT_PROGRESS: shape = 4; break;
    case CT_GRAB: shape = 5; break;
    case CT_GRABBING: shape = 6; break;
    case CT_NOTALLOWED: case CT_NODROP: shape = 7; break;
    case CT_EASTWESTRESIZE: case CT_EASTRESIZE: case CT_WESTRESIZE: case CT_COLUMNRESIZE: shape = 8; break;
    case CT_NORTHSOUTHRESIZE: case CT_NORTHRESIZE: case CT_SOUTHRESIZE: case CT_ROWRESIZE: shape = 9; break;
    case CT_MOVE: shape = 10; break;
    case CT_NONE: shape = 11; break;
    default: break;
    }
    mp_cursor(shape);
    return 1;
}
// Sites follow the desktop's dark mode (his pick 2026-11-21, live): DevTools' media
// emulation tells the page which colours it prefers, held across its navigations.
// Off-screen pages ignore the desktop's own setting and set_chrome_color_scheme
// (both tried 2026-11-21).
static int ask_id;  // every DevTools message's number, so an answer is told apart
static void scheme(void) {
    if (!host) return;
    char m[192];
    int n = snprintf(m, sizeof m,
                     "{\"id\":%d,\"method\":\"Emulation.setEmulatedMedia\",\"params\":{\"features\":"
                     "[{\"name\":\"prefers-color-scheme\",\"value\":\"%s\"}]}}",
                     ++ask_id, dark ? "dark" : "light");
    host->send_dev_tools_message(host, m, (size_t)n);
}

// The page's main scroll, for our bar over the card (`mp_ui::scroll::Bar`, his pick
// 2026-12-07; Chromium's own is hidden by our page add-on): where it is and how long the
// page is, asked of DevTools whenever the page scrolls, one question at a time.
static cef_dev_tools_message_observer_t watcher;
static cef_registration_t *watching;
static int asking;  // the layout question waiting for its answer, 0: none
static void measure(void) {
    if (!host || asking) return;
    char m[96];
    int n = snprintf(m, sizeof m, "{\"id\":%d,\"method\":\"Page.getLayoutMetrics\"}", ++ask_id);
    asking = ask_id;
    if (!host->send_dev_tools_message(host, m, (size_t)n)) asking = 0;
}
// The number after `key` inside the object named `in`, 0 when missing.
static double field(const char *json, const char *in, const char *key) {
    const char *at = strstr(json, in);
    at = at ? strstr(at, key) : NULL;
    return at ? strtod(at + strlen(key), NULL) : 0;
}
static void CEF_CALLBACK answered(cef_dev_tools_message_observer_t *self, cef_browser_t *b, int id, int ok,
                                  const void *result, size_t size) {
    (void)self; (void)b;
    if (id != asking) return;
    asking = 0;
    char *json = ok ? strndup(result, size) : NULL;  // not NUL-ended as it comes
    if (!json) return;
    mp_scroll(field(json, "\"cssVisualViewport\"", "\"pageY\":"), field(json, "\"cssContentSize\"", "\"height\":"));
    free(json);
}
static void CEF_CALLBACK scrolled(cef_render_handler_t *self, cef_browser_t *b, double x, double y) {
    (void)self; (void)b; (void)x; (void)y;
    measure();
}

static void CEF_CALLBACK made(cef_life_span_handler_t *self, cef_browser_t *b) {
    (void)self;
    browser = b;
    host = b->get_host(b);
    host->set_focus(host, 1);
    base(&watcher.base, sizeof watcher);
    watcher.on_dev_tools_method_result = answered;
    watching = host->add_dev_tools_message_observer(host, &watcher);
    scheme();
}
static void CEF_CALLBACK closing(cef_life_span_handler_t *self, cef_browser_t *b) {
    (void)self; (void)b;
    browser = NULL;
    host = NULL;
    asking = 0;
}
// A link that asks for a new window opens in this page (one tab until the tabs step).
static int CEF_CALLBACK before_popup(cef_life_span_handler_t *self, cef_browser_t *b, cef_frame_t *frame, int id,
                                     const cef_string_t *url, const cef_string_t *name, cef_window_open_disposition_t how,
                                     int gesture, const cef_popup_features_t *features, cef_window_info_t *info,
                                     cef_client_t **c, cef_browser_settings_t *settings, cef_dictionary_value_t **extra,
                                     int *no_js) {
    (void)self; (void)frame; (void)id; (void)name; (void)how; (void)gesture; (void)features; (void)info; (void)c;
    (void)settings; (void)extra; (void)no_js;
    if (url && url->length) {
        cef_frame_t *main = b->get_main_frame(b);
        main->load_url(main, url);
    }
    return 1;
}
static cef_render_handler_t *CEF_CALLBACK get_render(cef_client_t *self) { (void)self; return &render; }
static cef_display_handler_t *CEF_CALLBACK get_display(cef_client_t *self) { (void)self; return &display; }
static cef_life_span_handler_t *CEF_CALLBACK get_life(cef_client_t *self) { (void)self; return &life; }

// ---- start ----------------------------------------------------------------------------
static void CEF_CALLBACK ready(cef_browser_process_handler_t *self) {
    (void)self;
    cef_window_info_t win = {0};
    win.size = sizeof win;
    win.windowless_rendering_enabled = 1;
    cef_browser_settings_t bs = {0};
    bs.size = sizeof bs;
    bs.windowless_frame_rate = rate;
    bs.background_color = ground;  // an empty page shows our card's colour
    cef_string_t url = {0};
    set(&url, first_url);
    cef_browser_host_create_browser(&win, &client, &url, &bs, NULL, NULL);
    cef_string_clear(&url);
}
static void CEF_CALLBACK schedule(cef_browser_process_handler_t *self, int64_t delay_ms) {
    (void)self;
    mp_pump(delay_ms);
}
static cef_browser_process_handler_t *CEF_CALLBACK get_process(cef_app_t *self) { (void)self; return &process; }
// Chromium's unasked calls home off: the switches Google's own Puppeteer starts it with
// (packages/puppeteer-core/src/node/ChromeLauncher.ts, read 2026-11-21), less its test-only
// ones, plus CEF's own spell-check switch (it fetched a dictionary at start). The features
// below stop the calls a network log still showed (2026-11-21, named by their traffic
// annotations): AI Mode's check at start (`aim_eligibility_fetch`), the form helper's
// page reports (`autofill_query`). The add-on updater still fetched the on-device AI
// models list (component ceofaddefefcbblgcgnibnonglccbfja, asked for at every start,
// sending the PC's details): its address resolves to nothing, which outlasts the
// feature names Chromium keeps changing; no site uses it.
static const char *quiet[] = {
    "disable-background-networking", "disable-component-update", "disable-sync", "disable-default-apps",
    "disable-client-side-phishing-detection", "disable-breakpad", "metrics-recording-only", "no-first-run",
    "disable-spell-checking", "disable-search-engine-choice-screen",
};
static void CEF_CALLBACK switches(cef_app_t *self, const cef_string_t *type, cef_command_line_t *line) {
    (void)self;
    if (type && type->length) return;  // the helpers get theirs from the main process
    cef_string_t name = {0}, value = {0};
    for (size_t i = 0; i < sizeof quiet / sizeof *quiet; i++) {
        set(&name, quiet[i]);
        line->append_switch(line, &name);
    }
    // The wheel glides once, in our window (`mp_ui::scroll::Glide`, every app's): the page
    // is handed the glide's moves as they come, so its own smoothing would glide them twice.
    set(&name, "disable-smooth-scrolling");
    line->append_switch(line, &name);
    set(&name, "disable-features");
    set(&value, "Translate,MediaRouter,OptimizationHints,AimEnabled,AutofillServerCommunication");
    line->append_switch_with_value(line, &name, &value);
    set(&name, "host-resolver-rules");
    set(&value, "MAP update.googleapis.com ~NOTFOUND");
    line->append_switch_with_value(line, &name, &value);
    set(&name, "password-store");
    set(&value, "basic");
    line->append_switch_with_value(line, &name, &value);
    // The ad blockers, the makers' own add-ons as they are (`src/engine/addons.rs`): an
    // off-screen page runs them (measured on 156, 2026-12-07: network rules and scripts).
    if (addons && *addons) {
        set(&name, "load-extension");
        set(&value, addons);
        line->append_switch_with_value(line, &name, &value);
    }
    cef_string_clear(&name);
    cef_string_clear(&value);
}

// A helper process (the page's, the card's...) runs here and ends; -1 = we are the browser.
// No stack guard (CEF marks its own CefExecuteProcess the same, cef_app.h): the helpers
// split off with a new guard value (`--change-stack-guard-on-fork`) and end by returning
// through this function, so a guard here aborts every one of them at its end.
__attribute__((no_stack_protector)) int engine_helper(int argc, char **argv) {
    cef_api_hash(CEF_API_VERSION, 0);
    base(&app.base, sizeof app);
    app.get_browser_process_handler = get_process;
    app.on_before_command_line_processing = switches;
    cef_main_args_t args = { argc, argv };
    return cef_execute_process(&args, &app, NULL);
}

// The browser process: `folder` holds the profile (cookies, so log-ins stay), `url` the
// first page, `fps` the screen's real rate, `argb` the card's colour behind a page,
// `load` the add-on folders, comma-separated (empty: none).
int engine_start(int argc, char **argv, const char *folder, const char *url, int fps, int is_dark, uint32_t argb, const char *load) {
    first_url = strdup(url);
    addons = strdup(load);
    ground = argb;
    rate = fps > 0 ? fps : 60;
    dark = is_dark;
    base(&process.base, sizeof process);
    process.on_context_initialized = ready;
    process.on_schedule_message_pump_work = schedule;
    base(&client.base, sizeof client);
    client.get_render_handler = get_render;
    client.get_display_handler = get_display;
    client.get_life_span_handler = get_life;
    base(&render.base, sizeof render);
    render.get_view_rect = view_rect;
    render.get_screen_info = screen_info;
    render.on_popup_show = popup_show;
    render.on_popup_size = popup_size;
    render.on_paint = paint;
    render.on_scroll_offset_changed = scrolled;
    base(&display.base, sizeof display);
    display.on_title_change = title;
    display.on_address_change = address;
    display.on_cursor_change = cursor;
    base(&life.base, sizeof life);
    life.on_after_created = made;
    life.on_before_popup = before_popup;
    life.on_before_close = closing;

    cef_settings_t s = {0};
    s.size = sizeof s;
    s.no_sandbox = 0;
    s.windowless_rendering_enabled = 1;
    s.external_message_pump = 1;
    s.persist_session_cookies = 1;
    s.log_severity = LOGSEVERITY_ERROR;
    set(&s.resources_dir_path, "/usr/lib/cef");
    set(&s.locales_dir_path, "/usr/lib/cef/locales");
    // The profile is the folder's "Default" (CEF ignores a cache_path inside the root
    // and uses "Default" anyway, cef_types.h); an empty one would be incognito.
    set(&s.root_cache_path, folder);
    set(&s.cache_path, folder);
    cef_main_args_t args = { argc, argv };
    return cef_initialize(&args, &s, &app, NULL);
}

void engine_work(void) { cef_do_message_loop_work(); }
// Closes the page and lets the engine finish (it writes the cookies, so log-ins stay),
// at most 2 s, then stops it.
void engine_stop(void) {
    if (host) host->close_browser(host, 1);
    struct timespec nap = { 0, 10 * 1000 * 1000 };
    for (int i = 0; browser && i < 200; i++) { cef_do_message_loop_work(); nanosleep(&nap, NULL); }
    cef_shutdown();
}
void engine_dark(int on) { dark = on; scheme(); }
void engine_measure(void) { measure(); }
void engine_scroll_to(double y) {
    if (!host) return;
    char m[128];
    int n = snprintf(m, sizeof m, "{\"id\":%d,\"method\":\"Runtime.evaluate\",\"params\":{\"expression\":\"scrollTo(0,%.0f)\"}}", ++ask_id, y);
    host->send_dev_tools_message(host, m, (size_t)n);
}

// ---- what we tell the page (each does nothing until the page exists) -------------------
void engine_resized(void) { if (host) { host->notify_screen_info_changed(host); host->was_resized(host); } }
void engine_go(const char *url) {
    if (!browser) return;
    cef_frame_t *f = browser->get_main_frame(browser);
    cef_string_t u = {0};
    set(&u, url);
    f->load_url(f, &u);
    cef_string_clear(&u);
}
void engine_back(void) { if (browser) browser->go_back(browser); }
void engine_forward(void) { if (browser) browser->go_forward(browser); }
void engine_reload(void) { if (browser) browser->reload(browser); }
void engine_focus(int on) { if (host) host->set_focus(host, on); }
void engine_mouse_move(int x, int y, uint32_t mods, int leave) {
    if (!host) return;
    cef_mouse_event_t e = { x, y, mods };
    host->send_mouse_move_event(host, &e, leave);
}
void engine_mouse_click(int x, int y, uint32_t mods, int button, int up, int clicks) {
    if (!host) return;
    cef_mouse_event_t e = { x, y, mods };
    host->send_mouse_click_event(host, &e, (cef_mouse_button_type_t)button, up, clicks);
}
void engine_wheel(int x, int y, uint32_t mods, int dx, int dy) {
    if (!host) return;
    cef_mouse_event_t e = { x, y, mods };
    host->send_mouse_wheel_event(host, &e, dx, dy);
}
// kind: 0 key down, 1 key up, 2 a typed character.
void engine_key(int kind, int windows_code, int native_code, uint16_t character, uint32_t mods) {
    if (!host) return;
    cef_key_event_t e = {0};
    e.size = sizeof e;
    e.type = kind == 0 ? KEYEVENT_RAWKEYDOWN : kind == 1 ? KEYEVENT_KEYUP : KEYEVENT_CHAR;
    e.modifiers = mods;
    e.windows_key_code = kind == 2 ? character : windows_code;
    e.native_key_code = native_code;
    e.character = character;
    e.unmodified_character = character;
    host->send_key_event(host, &e);
}
