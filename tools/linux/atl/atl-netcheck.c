/*
 * atl-netcheck: what GLib's network monitor, which ATL's ConnectivityManager
 * asks, says about the network inside the Android tree. Built against the
 * tree's GLib by atl.sh; declared by hand, as the tree has no headers.
 */
#include <stdio.h>

typedef struct _GNetworkMonitor GNetworkMonitor;
extern GNetworkMonitor *g_network_monitor_get_default(void);
extern int g_network_monitor_get_network_available(GNetworkMonitor *);
extern int g_network_monitor_get_network_metered(GNetworkMonitor *);
extern int g_network_monitor_get_connectivity(GNetworkMonitor *);
extern const char *g_type_name_from_instance(void *);

int main(void) {
    GNetworkMonitor *m = g_network_monitor_get_default();
    printf("monitor %s: available %d, metered %d, connectivity %d\n", g_type_name_from_instance(m),
           g_network_monitor_get_network_available(m), g_network_monitor_get_network_metered(m), g_network_monitor_get_connectivity(m));
    return 0;
}
