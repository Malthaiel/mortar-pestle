// The one C file that knows Chromium (M&P Browser plan, step 1): the system's CEF
// (Arch's `cef`, /usr/lib/cef) through its C API, one browser a tab drawn off screen. It is
// half of the engine seam; `src/engine.rs` is the other half. Nothing else in the app
// knows the engine, so Servo or Ladybird can replace these two files later.
//
// Proven first in ~/Code/browser-bakeoff/cef-socket/host2.c (2026-11-12..20). Traps
// (memory `reference_cef_c_api_host_traps`): `cef_api_hash` first in every process;
// Chromium overwrites argv + environ for its process title, so every string we keep
// is our own copy; pages are made once the engine is ready (`on_context_initialized`).
//
// Threads: every engine call and callback below runs on the program's main thread
// (the external message pump: `engine_work` from the iced loop), except
// `on_schedule_message_pump_work`, which CEF calls from any thread.
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <string.h>
#include <sys/prctl.h>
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
#include "include/capi/cef_image_capi.h"
#include "include/capi/cef_request_handler_capi.h"
#include "include/capi/cef_values_capi.h"
#include "include/capi/cef_render_process_handler_capi.h"
#include "include/capi/cef_process_message_capi.h"
#include "include/capi/cef_v8_capi.h"

// Answered by src/engine.rs.
extern void mp_ready(void);
extern void mp_scroll(double y, double full);
extern void mp_pump(int64_t delay_ms);
extern void mp_paint(int popup, const void *pixels, int width, int height, const cef_rect_t *rects, size_t count);
extern void mp_popup(int show, int x, int y, int width, int height);
extern void mp_text(int id, int kind, const char *utf8);  // 0 title, 1 address
extern void mp_cursor(int shape);
extern void mp_view(int *width, int *height, float *scale);
extern void mp_opened(int id, int from, int shown);
extern void mp_closed(int id);
extern void mp_open(int from, const char *url, int shown);
extern void mp_logo(int id, const void *rgba, int width, int height);
extern void mp_sound(int id, const char *frame, int on);
extern void mp_renderer(int id, int client);
extern void mp_loading(int id, double share);

// Our objects live as long as the program: reference counts are not kept.
static void CEF_CALLBACK add_ref(cef_base_ref_counted_t *self) { (void)self; }
static int CEF_CALLBACK release(cef_base_ref_counted_t *self) { (void)self; return 1; }
static int CEF_CALLBACK one_ref(cef_base_ref_counted_t *self) { (void)self; return 1; }
static void base(cef_base_ref_counted_t *b, size_t size) {
    b->size = size; b->add_ref = add_ref; b->release = release;
    b->has_one_ref = one_ref; b->has_at_least_one_ref = one_ref;
}
static void set(cef_string_t *out, const char *s) { cef_string_utf8_to_utf16(s, strlen(s), out); }
// CEF's C API: a callback owns a reference to each object it is handed, a call that returns
// one hands us a reference, and an object handed to a call goes with ours (CEF's
// `cpptoc_ref_counted.h` Wrap / Unwrap, read 2026-12-08). Each is let go here once used;
// until 2026-12-08 none was, so every page event leaked a small wrapper.
static void let_go(void *o) {
    if (o) ((cef_base_ref_counted_t *)o)->release((cef_base_ref_counted_t *)o);
}

static cef_app_t app;
static cef_browser_process_handler_t process;
static cef_client_t client;
static cef_render_handler_t render;
static cef_display_handler_t display;
static cef_life_span_handler_t life;
static cef_dev_tools_message_observer_t watcher;
static char *addons;
static int dark, rate;
static uint32_t ground;

// The tabs' pages (M&P Browser step 3): one browser each, an asleep tab none. `shown` is
// the one in the card: input, the pointer's shape, the scroll's questions and the
// pictures are its alone; the rest are hidden, so they draw nothing.
#define PAGES 64
typedef struct {
    cef_download_image_callback_t logo;  // first: the logo's answer finds its page by it
    cef_browser_t *browser;
    cef_browser_host_t *host;
    cef_registration_t *watching;
    int id;
    char *asked;  // the logo address asked for last
} page_t;
static page_t pages[PAGES], *shown;
static int opening;                  // engine_open is making a browser: not a popup
static int popup_from, popup_shown;  // the popup on its way (`before_popup`)
static int id_of(cef_browser_t *b) { return b->get_identifier(b); }
static page_t *page_of(int id) {
    for (int i = 0; i < PAGES; i++)
        if (pages[i].browser && pages[i].id == id) return &pages[i];
    return NULL;
}
static int is_shown(cef_browser_t *b) { return shown && shown->id == id_of(b); }
static cef_browser_host_t *front(void) { return shown ? shown->host : NULL; }

// ---- what the page tells us ---------------------------------------------------------
static void send_text(int id, int kind, const cef_string_t *s) {
    cef_string_utf8_t t = {0};
    if (s) cef_string_utf16_to_utf8(s->str, s->length, &t);
    mp_text(id, kind, t.str ? t.str : "");
    cef_string_utf8_clear(&t);
}
static void CEF_CALLBACK view_rect(cef_render_handler_t *self, cef_browser_t *b, cef_rect_t *r) {
    (void)self;
    let_go(b);
    float scale;
    r->x = 0; r->y = 0;
    mp_view(&r->width, &r->height, &scale);
}
static int CEF_CALLBACK screen_info(cef_render_handler_t *self, cef_browser_t *b, cef_screen_info_t *info) {
    (void)self;
    let_go(b);
    int w, h;
    mp_view(&w, &h, &info->device_scale_factor);
    return 1;
}
static void CEF_CALLBACK popup_show(cef_render_handler_t *self, cef_browser_t *b, int show) {
    (void)self;
    int on = is_shown(b);
    let_go(b);
    if (!show && on) {
        mp_popup(0, 0, 0, 0, 0);
        shown->host->invalidate(shown->host, PET_VIEW);  // the page under the list draws again
    }
}
static void CEF_CALLBACK popup_size(cef_render_handler_t *self, cef_browser_t *b, const cef_rect_t *r) {
    (void)self;
    int on = is_shown(b);
    let_go(b);
    if (on) mp_popup(1, r->x, r->y, r->width, r->height);
}
static void CEF_CALLBACK paint(cef_render_handler_t *self, cef_browser_t *b, cef_paint_element_type_t type,
                               size_t count, cef_rect_t const *rects, const void *pixels, int width, int height) {
    (void)self;
    int on = is_shown(b);
    let_go(b);
    if (on) mp_paint(type == PET_POPUP, pixels, width, height, rects, count);
}
static void CEF_CALLBACK title(cef_display_handler_t *self, cef_browser_t *b, const cef_string_t *t) {
    (void)self;
    send_text(id_of(b), 0, t);
    let_go(b);
}
static void CEF_CALLBACK address(cef_display_handler_t *self, cef_browser_t *b, cef_frame_t *f, const cef_string_t *url) {
    (void)self;
    if (f->is_main(f)) send_text(id_of(b), 1, url);
    let_go(f);
    let_go(b);
}
// The page's logo for its tab: the first icon the page names, fetched by the engine (the
// page's cookies and cache), at most 48 dots, handed on as RGBA.
static void CEF_CALLBACK favicon(cef_display_handler_t *self, cef_browser_t *b, cef_string_list_t urls) {
    (void)self;
    page_t *p = page_of(id_of(b));
    let_go(b);
    cef_string_t url = {0};
    if (!p || !urls || !cef_string_list_size(urls) || !cef_string_list_value(urls, 0, &url)) return;
    cef_string_utf8_t u = {0};
    cef_string_utf16_to_utf8(url.str, url.length, &u);
    free(p->asked);
    p->asked = strdup(u.str ? u.str : "");
    cef_string_utf8_clear(&u);
    p->host->download_image(p->host, &url, 1, 48, 0, &p->logo);
    cef_string_clear(&url);
}
static void CEF_CALLBACK logo(cef_download_image_callback_t *self, const cef_string_t *url, int status, cef_image_t *image) {
    (void)status;
    page_t *p = (page_t *)self;  // `logo` is the page's first member
    if (!image) return;
    cef_string_utf8_t u = {0};
    if (url) cef_string_utf16_to_utf8(url->str, url->length, &u);
    int same = u.str && p->browser && p->asked && !strcmp(u.str, p->asked);
    cef_string_utf8_clear(&u);
    int w = 0, h = 0;
    // An older ask's answer is dropped.
    cef_binary_value_t *bits = same ? image->get_as_bitmap(image, 1.0f, CEF_COLOR_TYPE_RGBA_8888, CEF_ALPHA_TYPE_POSTMULTIPLIED, &w, &h) : NULL;
    let_go(image);
    if (!bits) return;
    size_t n = bits->get_size(bits);
    void *rgba = malloc(n);
    if (rgba && w > 0 && h > 0 && n == (size_t)w * h * 4 && bits->get_data(bits, rgba, n, 0) == n) mp_logo(p->id, rgba, w, h);
    free(rgba);
    bits->base.release(&bits->base);  // ours: a value the call made
}
// Our page add-on's word from each frame (`addon/sound.js`), "mp-sound <frame> <0|1>":
// whether it plays sound, so a tab playing sound never sleeps. Kept out of the console.
static int CEF_CALLBACK console(cef_display_handler_t *self, cef_browser_t *b, cef_log_severity_t level,
                                const cef_string_t *message, const cef_string_t *source, int line) {
    (void)self; (void)level; (void)source; (void)line;
    cef_string_utf8_t m = {0};
    if (message) cef_string_utf16_to_utf8(message->str, message->length, &m);
    char frame[32];
    int on = 0;
    int ours = m.str && sscanf(m.str, "mp-sound %31s %d", frame, &on) == 2;
    if (ours) mp_sound(id_of(b), frame, on);
    let_go(b);
    cef_string_utf8_clear(&m);
    return ours;
}
// How far the page has loaded, 0 to 1 (the tab card's watch face).
static void CEF_CALLBACK loading(cef_display_handler_t *self, cef_browser_t *b, double share) {
    (void)self;
    mp_loading(id_of(b), share);
    let_go(b);
}
// The engine's pointer shapes, cut to the ones the app can show (src/engine.rs `Cursor`).
static int CEF_CALLBACK cursor(cef_display_handler_t *self, cef_browser_t *b, cef_cursor_handle_t h,
                               cef_cursor_type_t type, const cef_cursor_info_t *custom) {
    (void)self; (void)h; (void)custom;
    int on = is_shown(b);
    let_go(b);
    if (!on) return 1;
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
static void scheme(cef_browser_host_t *h) {
    char m[192];
    int n = snprintf(m, sizeof m,
                     "{\"id\":%d,\"method\":\"Emulation.setEmulatedMedia\",\"params\":{\"features\":"
                     "[{\"name\":\"prefers-color-scheme\",\"value\":\"%s\"}]}}",
                     ++ask_id, dark ? "dark" : "light");
    h->send_dev_tools_message(h, m, (size_t)n);
}

// The page's main scroll, for our bar over the card (`mp_ui::scroll::Bar`, his pick
// 2026-12-07; Chromium's own is hidden by our page add-on): where it is and how long the
// page is, asked of DevTools whenever the page scrolls, one question at a time.
static int asking;  // the shown page's layout question waiting for its answer, 0: none
static void measure(void) {
    cef_browser_host_t *h = front();
    if (!h || asking) return;
    char m[96];
    int n = snprintf(m, sizeof m, "{\"id\":%d,\"method\":\"Page.getLayoutMetrics\"}", ++ask_id);
    asking = ask_id;
    if (!h->send_dev_tools_message(h, m, (size_t)n)) asking = 0;
}
// The number after `key` inside the object named `in`, 0 when missing.
static double field(const char *json, const char *in, const char *key) {
    const char *at = strstr(json, in);
    at = at ? strstr(at, key) : NULL;
    return at ? strtod(at + strlen(key), NULL) : 0;
}
static void CEF_CALLBACK answered(cef_dev_tools_message_observer_t *self, cef_browser_t *b, int id, int ok,
                                  const void *result, size_t size) {
    (void)self;
    int on = is_shown(b);
    let_go(b);
    if (id != asking) return;
    asking = 0;
    if (!on) return;
    char *json = ok ? strndup(result, size) : NULL;  // not NUL-ended as it comes
    if (!json) return;
    mp_scroll(field(json, "\"cssVisualViewport\"", "\"pageY\":"), field(json, "\"cssContentSize\"", "\"height\":"));
    free(json);
}
static void CEF_CALLBACK scrolled(cef_render_handler_t *self, cef_browser_t *b, double x, double y) {
    (void)self; (void)x; (void)y;
    int on = is_shown(b);
    let_go(b);
    if (on) measure();
}

// Every new browser gets a page, hidden till shown: ours (`engine_open`) or a popup the
// page asked for, which becomes a tab (`mp_opened`). It takes the caller's reference to `b`
// (the page keeps it, or lets it go when the page already holds one); no room: NULL, the
// reference still the caller's.
static page_t *adopt(cef_browser_t *b) {
    page_t *p = page_of(id_of(b));
    if (p) {
        let_go(b);
        return p;
    }
    for (int i = 0; i < PAGES && !p; i++)
        if (!pages[i].browser) p = &pages[i];
    if (!p) return NULL;
    p->browser = b;
    p->host = b->get_host(b);
    p->id = id_of(b);
    p->watching = p->host->add_dev_tools_message_observer(p->host, &watcher);
    p->host->was_hidden(p->host, 1);
    scheme(p->host);
    return p;
}
static void CEF_CALLBACK made(cef_life_span_handler_t *self, cef_browser_t *b) {
    (void)self;
    int ours = opening || page_of(id_of(b));
    page_t *p = adopt(b);
    if (!p) {
        cef_browser_host_t *h = b->get_host(b);
        h->close_browser(h, 1);
        let_go(h);
        let_go(b);
    } else if (!ours) {
        mp_opened(p->id, popup_from, popup_shown);
    }
}
static void CEF_CALLBACK closing(cef_life_span_handler_t *self, cef_browser_t *b) {
    (void)self;
    page_t *p = page_of(id_of(b));
    let_go(b);
    if (!p) return;
    if (p == shown) {
        shown = NULL;
        asking = 0;
    }
    if (p->watching) p->watching->base.release(&p->watching->base);
    let_go(p->host);
    let_go(p->browser);
    free(p->asked);
    int id = p->id;
    *p = (page_t){ .logo = p->logo };
    mp_closed(id);
}
// A link that asks for a new window becomes a tab (step 3): the engine makes the popup as
// one more off-screen page (`made`), so a log-in window keeps its opener and can close
// itself. A background link (middle click, Ctrl+click) opens unseen.
static int CEF_CALLBACK before_popup(cef_life_span_handler_t *self, cef_browser_t *b, cef_frame_t *frame, int id,
                                     const cef_string_t *url, const cef_string_t *name, cef_window_open_disposition_t how,
                                     int gesture, const cef_popup_features_t *features, cef_window_info_t *info,
                                     cef_client_t **c, cef_browser_settings_t *settings, cef_dictionary_value_t **extra,
                                     int *no_js) {
    (void)self; (void)frame; (void)id; (void)url; (void)name; (void)gesture; (void)features; (void)c;
    (void)settings; (void)extra; (void)no_js;
    info->windowless_rendering_enabled = 1;
    popup_from = id_of(b);
    popup_shown = how != CEF_WOD_NEW_BACKGROUND_TAB;
    let_go(frame);
    let_go(b);
    return 0;
}
static cef_render_handler_t *CEF_CALLBACK get_render(cef_client_t *self) { (void)self; return &render; }
static cef_display_handler_t *CEF_CALLBACK get_display(cef_client_t *self) { (void)self; return &display; }
static cef_life_span_handler_t *CEF_CALLBACK get_life(cef_client_t *self) { (void)self; return &life; }
// A link opened its own special way (Ctrl+click, a middle click: a new tab; Shift+click: a
// window) comes here, never to `before_popup` (cef_request_handler.h, checked by his
// hand test 2026-12-08): the app opens it as a new tab after this one, unseen when asked.
static cef_request_handler_t requests;
static int CEF_CALLBACK open_from_tab(cef_request_handler_t *self, cef_browser_t *b, cef_frame_t *f,
                                      const cef_string_t *url, cef_window_open_disposition_t how, int gesture) {
    (void)self; (void)gesture;
    int from = id_of(b);
    let_go(f);
    let_go(b);
    if (how != CEF_WOD_NEW_BACKGROUND_TAB && how != CEF_WOD_NEW_FOREGROUND_TAB && how != CEF_WOD_NEW_WINDOW && how != CEF_WOD_NEW_POPUP) return 0;
    cef_string_utf8_t u = {0};
    if (url) cef_string_utf16_to_utf8(url->str, url->length, &u);
    if (u.str && *u.str) mp_open(from, u.str, how != CEF_WOD_NEW_BACKGROUND_TAB);
    cef_string_utf8_clear(&u);
    return 1;
}
static cef_request_handler_t *CEF_CALLBACK get_requests(cef_client_t *self) { (void)self; return &requests; }

// ---- start ----------------------------------------------------------------------------
static void CEF_CALLBACK ready(cef_browser_process_handler_t *self) {
    (void)self;
    mp_ready();  // the first page is the app's to open (`engine_open`)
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

// ---- which processes draw a tab (its numbers in the tab card, `src/meter.rs`) ----------
// Chromium's sandbox gives a page's process process numbers of its own, so each page process
// tells the browser the browser's number for it, its `--renderer-client-id`, and takes the
// name `page <number>`, which the app reads from outside (`/proc/<pid>/comm`). Its command
// line can't tell: a page process is a copy of the zygote and keeps the zygote's (measured
// 2026-12-08: `--type=zygote`, no number, every one named `mp-browser`). Said as each frame's
// script starts (a frame from another site runs in a process of its own), on the process's
// main thread, whose name is the process's; the sandbox lets `PR_SET_NAME` through (Chromium
// names its own threads with it). CEF's C API: a callback owns a reference to
// each object it is handed (release it), and an object handed to a call goes with our
// reference (CEF's `cpptoc_ref_counted.h` Wrap / Unwrap, read 2026-12-08).
static const char *RENDERER = "mp-renderer";
static cef_render_process_handler_t renderer;
static void CEF_CALLBACK context_made(cef_render_process_handler_t *self, cef_browser_t *b, cef_frame_t *f,
                                      cef_v8_context_t *ctx) {
    (void)self;
    cef_command_line_t *line = cef_command_line_get_global();
    cef_string_t name = {0};
    set(&name, "renderer-client-id");
    cef_string_userfree_t v = line ? line->get_switch_value(line, &name) : NULL;
    int client = 0;
    if (v) {
        cef_string_utf8_t t = {0};
        cef_string_utf16_to_utf8(v->str, v->length, &t);
        client = t.str ? atoi(t.str) : 0;
        cef_string_utf8_clear(&t);
        cef_string_userfree_free(v);
    }
    if (line) line->base.release(&line->base);
    if (client > 0) {
        char me[16];
        snprintf(me, sizeof me, "page %d", client);  // 15 letters at most, the kernel's limit
        prctl(PR_SET_NAME, me);
        set(&name, RENDERER);
        cef_process_message_t *m = cef_process_message_create(&name);
        cef_list_value_t *args = m->get_argument_list(m);
        args->set_int(args, 0, client);
        args->base.release(&args->base);
        f->send_process_message(f, PID_BROWSER, m);  // m goes with the call
    }
    cef_string_clear(&name);
    let_go(ctx);
    let_go(f);
    let_go(b);
}
static cef_render_process_handler_t *CEF_CALLBACK get_renderer(cef_app_t *self) { (void)self; return &renderer; }
// The browser process hears it.
static int CEF_CALLBACK heard(cef_client_t *self, cef_browser_t *b, cef_frame_t *f, cef_process_id_t from,
                              cef_process_message_t *m) {
    (void)self; (void)from;
    cef_string_userfree_t n = m->get_name(m);
    cef_string_utf8_t t = {0};
    if (n) cef_string_utf16_to_utf8(n->str, n->length, &t);
    int ours = t.str && strcmp(t.str, RENDERER) == 0;
    if (ours) {
        cef_list_value_t *args = m->get_argument_list(m);
        mp_renderer(id_of(b), args->get_int(args, 0));
        args->base.release(&args->base);
    }
    cef_string_utf8_clear(&t);
    if (n) cef_string_userfree_free(n);
    let_go(m);
    let_go(f);
    let_go(b);
    return ours;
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
    base(&renderer.base, sizeof renderer);
    renderer.on_context_created = context_made;
    app.get_render_process_handler = get_renderer;
    cef_main_args_t args = { argc, argv };
    return cef_execute_process(&args, &app, NULL);
}

// The browser process: `folder` holds the profile (cookies, so log-ins stay), `fps` the
// screen's real rate, `argb` the card's colour behind a page, `load` the add-on folders,
// comma-separated (empty: none). Pages come once it is ready (`mp_ready`).
int engine_start(int argc, char **argv, const char *folder, int fps, int is_dark, uint32_t argb, const char *load) {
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
    client.get_request_handler = get_requests;
    client.on_process_message_received = heard;
    base(&requests.base, sizeof requests);
    requests.on_open_urlfrom_tab = open_from_tab;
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
    display.on_favicon_urlchange = favicon;
    display.on_console_message = console;
    display.on_loading_progress_change = loading;
    base(&watcher.base, sizeof watcher);
    watcher.on_dev_tools_method_result = answered;
    for (int i = 0; i < PAGES; i++) {
        base(&pages[i].logo.base, sizeof pages[i].logo);
        pages[i].logo.on_download_image_finished = logo;
    }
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
static int open_pages(void) {
    int n = 0;
    for (int i = 0; i < PAGES; i++) n += pages[i].browser != NULL;
    return n;
}
// Closes every page and lets the engine finish (it writes the cookies, so log-ins stay),
// at most 2 s, then stops it.
void engine_stop(void) {
    for (int i = 0; i < PAGES; i++)
        if (pages[i].browser) pages[i].host->close_browser(pages[i].host, 1);
    struct timespec nap = { 0, 10 * 1000 * 1000 };
    for (int i = 0; open_pages() && i < 200; i++) { cef_do_message_loop_work(); nanosleep(&nap, NULL); }
    cef_shutdown();
}
void engine_dark(int on) {
    dark = on;
    for (int i = 0; i < PAGES; i++)
        if (pages[i].browser) scheme(pages[i].host);
}
void engine_measure(void) { measure(); }
void engine_scroll_to(double y) {
    cef_browser_host_t *h = front();
    if (!h) return;
    char m[128];
    int n = snprintf(m, sizeof m, "{\"id\":%d,\"method\":\"Runtime.evaluate\",\"params\":{\"expression\":\"scrollTo(0,%.0f)\"}}", ++ask_id, y);
    h->send_dev_tools_message(h, m, (size_t)n);
}

// ---- the tabs' pages ------------------------------------------------------------------
// A new page at `url`, hidden till shown: its id, or -1 (not ready yet, or no room).
int engine_open(const char *url) {
    cef_window_info_t win = {0};
    win.size = sizeof win;
    win.windowless_rendering_enabled = 1;
    cef_browser_settings_t bs = {0};
    bs.size = sizeof bs;
    bs.windowless_frame_rate = rate;
    bs.background_color = ground;  // an empty page shows our card's colour
    cef_string_t u = {0};
    set(&u, url);
    opening = 1;
    cef_browser_t *b = cef_browser_host_create_browser_sync(&win, &client, &u, &bs, NULL, NULL);
    opening = 0;
    cef_string_clear(&u);
    page_t *p = b ? adopt(b) : NULL;
    if (b && !p) {
        cef_browser_host_t *h = b->get_host(b);
        h->close_browser(h, 1);
        let_go(h);
        let_go(b);
    }
    return p ? p->id : -1;
}
// Puts page `id` in the card: the one shown before is hidden (it draws nothing), this one
// draws a whole first picture at the card's size and is asked where its scroll is.
void engine_show(int id) {
    page_t *p = page_of(id);
    if (!p || p == shown) return;
    if (shown) {
        shown->host->set_focus(shown->host, 0);
        shown->host->was_hidden(shown->host, 1);
    }
    mp_popup(0, 0, 0, 0, 0);  // the hidden page's open list goes with it
    shown = p;
    asking = 0;
    p->host->was_hidden(p->host, 0);
    p->host->notify_screen_info_changed(p->host);
    p->host->was_resized(p->host);
    p->host->invalidate(p->host, PET_VIEW);
    measure();
}
// The page ends (`closing` tells the app, `mp_closed`).
void engine_close(int id) {
    page_t *p = page_of(id);
    if (p) p->host->close_browser(p->host, 1);
}

// The tab card's watch face's tools on page `id` (his picks 2026-12-08). Chromium keeps each
// site's zoom itself and refuses past its ends (`can_zoom`, 25% and 500%).
void engine_mute(int id, int on) {
    page_t *p = page_of(id);
    if (p) p->host->set_audio_muted(p->host, on);
}
static cef_zoom_command_t way(int bigger) { return bigger ? CEF_ZOOM_COMMAND_IN : CEF_ZOOM_COMMAND_OUT; }
void engine_zoom(int id, int bigger) {
    page_t *p = page_of(id);
    if (p) p->host->zoom(p->host, way(bigger));
}
int engine_can_zoom(int id, int bigger) {
    page_t *p = page_of(id);
    return p && p->host->can_zoom(p->host, way(bigger));
}

// ---- what we tell the shown page (each does nothing while none is shown) ---------------
void engine_resized(void) {
    cef_browser_host_t *h = front();
    if (h) { h->notify_screen_info_changed(h); h->was_resized(h); }
}
void engine_go(const char *url) {
    if (!shown) return;
    cef_frame_t *f = shown->browser->get_main_frame(shown->browser);
    cef_string_t u = {0};
    set(&u, url);
    f->load_url(f, &u);
    let_go(f);
    cef_string_clear(&u);
}
void engine_back(void) { if (shown) shown->browser->go_back(shown->browser); }
void engine_forward(void) { if (shown) shown->browser->go_forward(shown->browser); }
void engine_reload(void) { if (shown) shown->browser->reload(shown->browser); }
void engine_focus(int on) { cef_browser_host_t *h = front(); if (h) h->set_focus(h, on); }
void engine_mouse_move(int x, int y, uint32_t mods, int leave) {
    cef_browser_host_t *h = front();
    if (!h) return;
    cef_mouse_event_t e = { x, y, mods };
    h->send_mouse_move_event(h, &e, leave);
}
void engine_mouse_click(int x, int y, uint32_t mods, int button, int up, int clicks) {
    cef_browser_host_t *h = front();
    if (!h) return;
    cef_mouse_event_t e = { x, y, mods };
    h->send_mouse_click_event(h, &e, (cef_mouse_button_type_t)button, up, clicks);
}
void engine_wheel(int x, int y, uint32_t mods, int dx, int dy) {
    cef_browser_host_t *h = front();
    if (!h) return;
    cef_mouse_event_t e = { x, y, mods };
    h->send_mouse_wheel_event(h, &e, dx, dy);
}
// kind: 0 key down, 1 key up, 2 a typed character.
void engine_key(int kind, int windows_code, int native_code, uint16_t character, uint32_t mods) {
    cef_browser_host_t *h = front();
    if (!h) return;
    cef_key_event_t e = {0};
    e.size = sizeof e;
    e.type = kind == 0 ? KEYEVENT_RAWKEYDOWN : kind == 1 ? KEYEVENT_KEYUP : KEYEVENT_CHAR;
    e.modifiers = mods;
    e.windows_key_code = kind == 2 ? character : windows_code;
    e.native_key_code = native_code;
    e.character = character;
    e.unmodified_character = character;
    h->send_key_event(h, &e);
}
