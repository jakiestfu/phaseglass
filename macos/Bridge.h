#pragma once
#include <stdbool.h>
#include <stdint.h>
#include <stddef.h>
typedef struct {
    double x, y, dx, dy, distance, nm, watts, fraction, incidence;
    double normalX, normalY;
    double samplePitch, spectralPitch, sampleAngle, spectralAngle;
    int32_t source, hit, secondary, tir, launch, contact;
} LightRay;
typedef void (*RayReceiver)(void *, const LightRay *, size_t);
// The ray buffer is borrowed only during the synchronous callback.
// Strings returned by phaseglass_request must be released with phaseglass_free.
char *phaseglass_request(const char *command, const char *payload, void *context, RayReceiver receive);
void phaseglass_free(char *result);
const float *phaseglass_disk_filaments(void);
bool phaseglass_radial_samples(double height, float *output, size_t count);

// One display per wave bench. Only the main thread calls these functions.
// Pixel and plot slices are borrowed until the next frame or release.
typedef struct WaveDisplay WaveDisplay;
typedef struct {
    const uint8_t *rgba;
    const double *curve;
    const uint64_t *histogram;
    size_t width, height, bins;
    uint64_t count;
    float half_gap, radius, period, overlap, left, right, brightness;
} WaveFrame;
WaveDisplay *phaseglass_wave_new(const char *items);
WaveFrame phaseglass_wave_frame(WaveDisplay *, double time, double events, bool clear);
void phaseglass_wave_free(WaveDisplay *);

// Copies the display image into the caller's buffer. The returned JSON
// metadata is owned by the caller and released with phaseglass_free.
// Each stroke contains eight floats. The receiver copies the borrowed array
// before returning. Returning false requests CPU composition.
typedef bool (*StrokeReceiver)(void *,const float *,size_t);
char *phaseglass_study(const char *settings, uint8_t *rgba, size_t length, void *context, StrokeReceiver receive);
