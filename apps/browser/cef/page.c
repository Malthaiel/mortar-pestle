// The page holder's picture (M&P Browser plan, step 1, his approved new part): a Wayland
// subsurface BELOW our iced window, which leaves the card's area see-through, so the
// page shows through it while the address box and menus draw over it. Its input region
// is empty: clicks land on the window, which passes them to the engine.
//
// The engine hands over the whole page each time it draws, with the rectangles that
// changed (his pick 2026-11-21: through memory, the simplest way). Each of up to three
// shm buffers remembers the box it missed while the compositor held it, so only
// changed rows are copied. Made on iced's own Wayland connection (its display), with a
// queue of our own for the buffers' release events.
#define _GNU_SOURCE
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>

struct box { int x, y, w, h; };  // the engine's rectangle (cef_rect_t)

static struct wl_display *display;
static struct wl_event_queue *queue;
static struct wl_compositor *compositor;
static struct wl_subcompositor *subcompositor;
static struct wl_shm *shm;
static struct wl_surface *surface;
static struct wl_subsurface *sub;

#define SLOTS 3
static struct slot { struct wl_buffer *buffer; uint8_t *map; int busy, used; struct box missed; } slots[SLOTS];
static int width, height, front = -1;
static struct box popup;  // where a site's open list sits, w 0 when none
static uint8_t *popup_px;

static void global(void *d, struct wl_registry *r, uint32_t name, const char *iface, uint32_t version) {
    (void)d; (void)version;
    if (!strcmp(iface, "wl_compositor")) compositor = wl_registry_bind(r, name, &wl_compositor_interface, 4);
    else if (!strcmp(iface, "wl_subcompositor")) subcompositor = wl_registry_bind(r, name, &wl_subcompositor_interface, 1);
    else if (!strcmp(iface, "wl_shm")) shm = wl_registry_bind(r, name, &wl_shm_interface, 1);
}
static void global_gone(void *d, struct wl_registry *r, uint32_t name) { (void)d; (void)r; (void)name; }
static const struct wl_registry_listener registry_l = { global, global_gone };
static void released(void *d, struct wl_buffer *b) { (void)b; ((struct slot *)d)->busy = 0; }
static const struct wl_buffer_listener buffer_l = { released };

int page_open(struct wl_display *d, struct wl_surface *parent) {
    display = d;
    queue = wl_display_create_queue(d);
    struct wl_display *wrapped = wl_proxy_create_wrapper(d);
    wl_proxy_set_queue((struct wl_proxy *)wrapped, queue);
    struct wl_registry *registry = wl_display_get_registry(wrapped);
    wl_proxy_wrapper_destroy(wrapped);
    wl_registry_add_listener(registry, &registry_l, NULL);
    wl_display_roundtrip_queue(d, queue);
    wl_registry_destroy(registry);
    if (!compositor || !subcompositor || !shm) return 0;
    surface = wl_compositor_create_surface(compositor);
    sub = wl_subcompositor_get_subsurface(subcompositor, surface, parent);
    wl_subsurface_place_below(sub, parent);
    wl_subsurface_set_desync(sub);
    struct wl_region *none = wl_compositor_create_region(compositor);
    wl_surface_set_input_region(surface, none);
    wl_region_destroy(none);
    wl_surface_commit(surface);
    wl_display_flush(d);
    return 1;
}

// Where the card sits in the window; the compositor moves it with the window's next picture.
void page_place(int x, int y) {
    if (sub) wl_subsurface_set_position(sub, x, y);
}

static void unite(struct box *a, struct box b) {
    if (b.w <= 0 || b.h <= 0) return;
    if (a->w <= 0 || a->h <= 0) { *a = b; return; }
    int x1 = a->x + a->w > b.x + b.w ? a->x + a->w : b.x + b.w, y1 = a->y + a->h > b.y + b.h ? a->y + a->h : b.y + b.h;
    a->x = a->x < b.x ? a->x : b.x; a->y = a->y < b.y ? a->y : b.y;
    a->w = x1 - a->x; a->h = y1 - a->y;
}
static void drop_slots(void) {
    for (int i = 0; i < SLOTS; i++) if (slots[i].used) {
        wl_buffer_destroy(slots[i].buffer);
        munmap(slots[i].map, (size_t)width * height * 4);
        slots[i] = (struct slot){0};
    }
    front = -1;
}
// A buffer the compositor doesn't hold, made when none is free; -1 if three are held.
static int free_slot(void) {
    wl_display_dispatch_queue_pending(display, queue);
    for (int i = 0; i < SLOTS; i++) if (slots[i].used && !slots[i].busy) return i;
    for (int i = 0; i < SLOTS; i++) if (!slots[i].used) {
        size_t len = (size_t)width * height * 4;
        int fd = memfd_create("mp-browser-page", MFD_CLOEXEC);
        if (fd < 0 || ftruncate(fd, (off_t)len) < 0) { if (fd >= 0) close(fd); return -1; }
        uint8_t *map = mmap(NULL, len, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
        struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, (int32_t)len);
        close(fd);
        if (map == MAP_FAILED) { wl_shm_pool_destroy(pool); return -1; }
        struct slot *s = &slots[i];
        s->buffer = wl_shm_pool_create_buffer(pool, 0, width, height, width * 4, WL_SHM_FORMAT_XRGB8888);
        wl_shm_pool_destroy(pool);
        wl_proxy_set_queue((struct wl_proxy *)s->buffer, queue);
        wl_buffer_add_listener(s->buffer, &buffer_l, s);
        s->map = map; s->used = 1; s->busy = 0;
        s->missed = (struct box){ 0, 0, width, height };
        return i;
    }
    return -1;
}
static void copy(uint8_t *to, const uint8_t *from, int stride_px, struct box b) {
    for (int y = b.y; y < b.y + b.h; y++)
        memcpy(to + ((size_t)y * stride_px + b.x) * 4, from + ((size_t)y * stride_px + b.x) * 4, (size_t)b.w * 4);
}
static struct box clip(struct box b, int w, int h) {
    int x0 = b.x < 0 ? 0 : b.x, y0 = b.y < 0 ? 0 : b.y;
    int x1 = b.x + b.w > w ? w : b.x + b.w, y1 = b.y + b.h > h ? h : b.y + b.h;
    return (struct box){ x0, y0, x1 > x0 ? x1 - x0 : 0, y1 > y0 ? y1 - y0 : 0 };
}
static void lay_popup(uint8_t *map) {
    if (!popup_px || popup.w <= 0) return;
    for (int y = 0; y < popup.h; y++) {
        int ty = popup.y + y;
        if (ty < 0 || ty >= height) continue;
        int x0 = popup.x < 0 ? -popup.x : 0, x1 = popup.x + popup.w > width ? width - popup.x : popup.w;
        if (x1 > x0) memcpy(map + ((size_t)ty * width + popup.x + x0) * 4, popup_px + ((size_t)y * popup.w + x0) * 4, (size_t)(x1 - x0) * 4);
    }
}
static void show(int i, struct box damage) {
    struct slot *s = &slots[i];
    wl_surface_attach(surface, s->buffer, 0, 0);
    wl_surface_damage_buffer(surface, damage.x, damage.y, damage.w, damage.h);
    wl_surface_commit(surface);
    wl_display_flush(display);
    s->busy = 1;
    front = i;
}

// The page's picture, or a site's open list (popup) at its own size.
void page_paint(int is_popup, const uint8_t *px, int w, int h, const struct box *rects, size_t count) {
    if (!surface) return;
    if (is_popup) {
        if (w != popup.w || h != popup.h || front < 0) return;
        free(popup_px);
        popup_px = malloc((size_t)w * h * 4);
        if (!popup_px) return;
        memcpy(popup_px, px, (size_t)w * h * 4);
        int i = free_slot();
        if (i < 0) return;
        if (i != front) memcpy(slots[i].map, slots[front].map, (size_t)width * height * 4);
        slots[i].missed = (struct box){0};
        lay_popup(slots[i].map);
        show(i, clip(popup, width, height));
        return;
    }
    if (w != width || h != height) { drop_slots(); width = w; height = h; }
    struct box changed = {0};
    for (size_t k = 0; k < count; k++) unite(&changed, clip(rects[k], w, h));
    int i = free_slot();
    if (i < 0) {  // all held: remember it, the next picture brings it
        for (int k = 0; k < SLOTS; k++) unite(&slots[k].missed, changed);
        return;
    }
    struct slot *s = &slots[i];
    struct box todo = s->missed;
    unite(&todo, changed);
    copy(s->map, px, w, todo);
    s->missed = (struct box){0};
    for (int k = 0; k < SLOTS; k++) if (k != i) unite(&slots[k].missed, changed);
    if (popup.w > 0) { lay_popup(s->map); unite(&todo, clip(popup, w, h)); }
    show(i, todo);
}

// A site's list opened (its place in the page) or closed (show 0).
void page_popup(int on, int x, int y, int w, int h) {
    if (!on) {
        for (int k = 0; k < SLOTS; k++) unite(&slots[k].missed, clip(popup, width, height));
        popup = (struct box){0};
        free(popup_px);
        popup_px = NULL;
        return;
    }
    popup = (struct box){ x, y, w, h };
}
