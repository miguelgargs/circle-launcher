// Prints a message on each quick double tap of the left SUPER key.
// Needs a compositor with xx-hotkey-v1 (Hyprland 0.57 or later).

#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include <wayland-client.h>
#include <xkbcommon/xkbcommon-keysyms.h>

#include "xx-hotkey-v1-client-protocol.h"

#define DOUBLE_TAP_MS 300

struct app {
    struct xx_hotkey_manager_v1 *manager;
    uint32_t last_tap;
    bool have_tap;
    bool running;
};

// Replace the body of this function with the toggle() of your app.
static void on_double_super(void)
{
    puts("double super!");
    fflush(stdout);
}

static void on_bound(void *data, struct xx_hotkey_v1 *hotkey)
{
    (void)data; (void)hotkey;
    puts("Ready. Tap SUPER two times.");
    fflush(stdout);
}

static void on_denied(void *data, struct xx_hotkey_v1 *hotkey,
                      uint32_t reason, const char *message)
{
    (void)hotkey;
    struct app *app = data;
    fprintf(stderr, "Hotkey denied (reason %u): %s\n", reason, message);
    app->running = false;
}

static void on_revoked(void *data, struct xx_hotkey_v1 *hotkey,
                       const char *message)
{
    (void)hotkey;
    struct app *app = data;
    fprintf(stderr, "Hotkey revoked: %s\n", message);
    app->running = false;
}

static void on_triggered(void *data, struct xx_hotkey_v1 *hotkey,
                         uint32_t serial, uint32_t time)
{
    (void)hotkey; (void)serial;
    struct app *app = data;

    if (app->have_tap && time - app->last_tap <= DOUBLE_TAP_MS) {
        app->have_tap = false;
        on_double_super();
    } else {
        app->have_tap = true;
        app->last_tap = time;
    }
}

static void on_released(void *data, struct xx_hotkey_v1 *hotkey,
                        uint32_t serial, uint32_t time)
{
    (void)data; (void)hotkey; (void)serial; (void)time;
}

static const struct xx_hotkey_v1_listener hotkey_listener = {
    .bound = on_bound,
    .denied = on_denied,
    .revoked = on_revoked,
    .triggered = on_triggered,
    .released = on_released,
};

static void on_global(void *data, struct wl_registry *registry, uint32_t name,
                      const char *interface, uint32_t version)
{
    (void)version;
    struct app *app = data;
    if (strcmp(interface, xx_hotkey_manager_v1_interface.name) == 0)
        app->manager = wl_registry_bind(registry, name,
                                        &xx_hotkey_manager_v1_interface, 1);
}

static void on_global_remove(void *data, struct wl_registry *registry,
                             uint32_t name)
{
    (void)data; (void)registry; (void)name;
}

static const struct wl_registry_listener registry_listener = {
    .global = on_global,
    .global_remove = on_global_remove,
};

int main(void)
{
    struct app app = { .running = true };

    struct wl_display *display = wl_display_connect(NULL);
    if (!display) {
        fprintf(stderr, "Cannot connect to Wayland: %s\n", strerror(errno));
        return 1;
    }

    struct wl_registry *registry = wl_display_get_registry(display);
    wl_registry_add_listener(registry, &registry_listener, &app);
    wl_display_roundtrip(display);

    if (!app.manager) {
        fputs("This compositor does not have xx-hotkey-v1.\n", stderr);
        wl_display_disconnect(display);
        return 1;
    }

    xx_hotkey_manager_v1_set_app_id(app.manager, "double-super-test");

    struct xx_hotkey_v1 *hotkey =
        xx_hotkey_manager_v1_create_hotkey(app.manager);
    xx_hotkey_v1_add_listener(hotkey, &hotkey_listener, &app);
    xx_hotkey_v1_set_description(hotkey, "Double tap SUPER");
    xx_hotkey_v1_set_key_trigger(hotkey, XKB_KEY_Super_L, 0);
    xx_hotkey_v1_commit(hotkey);

    while (app.running && wl_display_dispatch(display) != -1)
        ;

    xx_hotkey_v1_destroy(hotkey);
    xx_hotkey_manager_v1_destroy(app.manager);
    wl_registry_destroy(registry);
    wl_display_disconnect(display);
    return 1;
}
