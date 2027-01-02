#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef struct {
  const char *model, *lexicon, *tokens, *data_dir;
  float noise_scale, noise_scale_w, length_scale;
  const char *dict_dir;
} Vits;

typedef struct {
  const char *duration_predictor, *text_encoder, *vector_estimator, *vocoder;
  const char *tts_json, *unicode_indexer, *voice_style;
} Supertonic;

typedef struct {
  Vits vits;
  int32_t num_threads, debug;
  const char *provider;
  const void *other_models[37];
  Supertonic supertonic;
  const char *rule_fsts;
  int32_t max_num_sentences;
  const char *rule_fars;
  float silence_scale;
} Config;

typedef struct {
  float silence_scale, speed;
  int32_t sid;
  const float *reference_audio;
  int32_t reference_audio_len, reference_sample_rate;
  const char *reference_text;
  int32_t num_steps;
  const char *extra;
} Generation;

typedef struct {
  const float *samples;
  int32_t n, sample_rate;
} Audio;

static char spoken[65536];

static int ends(const char *path, const char *name) {
  size_t size = strlen(path), tail = strlen(name);
  return size > tail && !strcmp(path + size - tail, name);
}

const void *SherpaOnnxCreateOfflineTts(const Config *config) {
  const Supertonic *voice = &config->supertonic;
  int fine = config->num_threads > 0 && !strcmp(config->provider, "cpu") &&
             ends(voice->duration_predictor, "/voice/duration_predictor.int8.onnx") &&
             ends(voice->voice_style, "/voice/voice.bin") && !config->vits.model;
  return fine ? spoken : NULL;
}

const Audio *SherpaOnnxOfflineTtsGenerateWithConfig(const void *tts, const char *text,
                                                    const Generation *config, void *callback, void *arg) {
  static Audio audio = {(const float *)spoken, 1, 24000};
  char command[4096] = "";
  FILE *file = fopen("/proc/self/cmdline", "r");
  size_t size = fread(command, 1, sizeof command - 1, file);
  fclose(file);
  for (size_t i = 0; i + 1 < size; i++)
    if (!command[i]) command[i] = ' ';
  snprintf(spoken, sizeof spoken, "RIFF[%s,%d,%g,\"%s\",\"%s\"]", config->extra, config->sid,
           config->speed, text, command);
  return strstr(text, "unreadable") ? NULL : &audio;
}

int32_t SherpaOnnxWriteWave(const float *samples, int32_t n, int32_t rate, const char *path) {
  FILE *file = fopen(path, "w");
  return file && fputs((const char *)samples, file) >= 0 && !fclose(file);
}
