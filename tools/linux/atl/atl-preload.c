/* libatl_preload.so: fixes to ATL's native EGL glue (libandroid's
 * bionic_* functions), which the packaged libandroid.so is built without.
 * atl-run puts it in LD_PRELOAD; the bionic linker resolves an app's EGL
 * calls to the bionic_* names in the global scope, so these come first
 * and reach ATL's own through RTLD_NEXT. Only libc: no headers of EGL. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stddef.h>

/* ATL answers eglGetCurrentSurface from the surfaces it emulates for
 * windows (made current with no real surface), and NULL for any other:
 * a context current on a pbuffer, as the resource-upload contexts of map
 * engines (Organic Maps' Drape) are, then looks invalid, so they upload
 * nothing and the map stays empty. Ask EGL for those. */
void *bionic_eglGetCurrentSurface(int readdraw)
{
	static void *(*atl)(int);
	static void *(*egl)(int);
	if (!atl)
		atl = (void *(*)(int))dlsym(RTLD_NEXT, "bionic_eglGetCurrentSurface");
	if (!egl)
		egl = (void *(*)(int))dlsym(RTLD_DEFAULT, "eglGetCurrentSurface");
	void *surface = atl ? atl(readdraw) : NULL;
	if (!surface && egl)
		surface = egl(readdraw);
	return surface;
}
