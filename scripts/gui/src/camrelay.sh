#!/bin/sh
# +relay traces only the calls these modules make (sweep-camtasia-cert.steps).
cd /usr/lib/wine || exit 1
./wine64 reg add 'HKCU\Software\Wine\Debug' /v RelayFromInclude /d 'EditorInterop.dll;InteropDependencies.dll' /f
