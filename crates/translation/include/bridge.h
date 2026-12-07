#pragma once
#include "rust/cxx.h"
#include <memory>
#include <string>

namespace subsgen {
class Translator {
public:
  struct Impl;
  explicit Translator(std::unique_ptr<Impl> impl);
  ~Translator();
  rust::Vec<rust::String> translate_batch(rust::Slice<const rust::String> texts, rust::Str source, rust::Str target);
private:
  std::unique_ptr<Impl> impl_;
};
std::unique_ptr<Translator> make_translator(rust::Str path, rust::Str family, rust::Str device, size_t threads);
void cancel_translation();
size_t cuda_devices();
}
