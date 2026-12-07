#include "bridge.h"
#include <ctranslate2/translator.h>
#include <ctranslate2/devices.h>
#include <sentencepiece_processor.h>
#include <atomic>
#include <filesystem>
#include <stdexcept>
#include <algorithm>
#include <cstdlib>

namespace subsgen {
static std::atomic<bool> cancelled{false};
struct Translator::Impl {
  std::unique_ptr<ctranslate2::Translator> engine;
  sentencepiece::SentencePieceProcessor tokenizer;
  std::string family;
  size_t replicas = 1;
};
Translator::Translator(std::unique_ptr<Impl> impl):impl_(std::move(impl)) {}
Translator::~Translator() = default;
void cancel_translation() { cancelled.store(true); }
size_t cuda_devices() {
  try { return ctranslate2::get_device_count(ctranslate2::Device::CUDA); } catch (...) { return 0; }
}
std::unique_ptr<Translator> make_translator(rust::Str path, rust::Str family, rust::Str device, size_t threads) {
  cancelled.store(false);
  auto impl=std::make_unique<Translator::Impl>(); impl->family=std::string(family);
  if (impl->family!="m2m100" && impl->family!="madlad") throw std::runtime_error("Unsupported translation model family");
  const auto root=std::filesystem::u8path(std::string(path));
  const auto sp=root/(impl->family=="m2m100" ? "sentencepiece.bpe.model" : "spiece.model");
  const auto status=impl->tokenizer.Load(sp.u8string());
  if (!status.ok()) throw std::runtime_error(status.ToString());
  ctranslate2::ReplicaPoolConfig config;
  const auto target=std::string(device)=="cuda" ? ctranslate2::Device::CUDA : ctranslate2::Device::CPU;
  const auto requested=std::getenv("SUBSGEN_TRANSLATION_REPLICAS");
  const size_t default_replicas=(target==ctranslate2::Device::CPU && threads>=4) ? 2 : 1;
  impl->replicas=target==ctranslate2::Device::CPU
    ? std::clamp<size_t>(requested ? std::strtoul(requested,nullptr,10) : default_replicas,1,std::min<size_t>(4,std::max<size_t>(1,threads)))
    : 1;
  config.num_threads_per_replica=std::max<size_t>(1,threads/impl->replicas);
  ctranslate2::models::ModelLoader loader(root.u8string());
  loader.device=target; loader.compute_type=ctranslate2::ComputeType::AUTO;
  loader.num_replicas_per_device=impl->replicas;
  impl->engine=std::make_unique<ctranslate2::Translator>(loader,config);
  return std::make_unique<Translator>(std::move(impl));
}
rust::Vec<rust::String> Translator::translate_batch(rust::Slice<const rust::String> texts, rust::Str source, rust::Str target) {
  if (cancelled.load()) throw std::runtime_error("Cancelled");
  std::vector<std::vector<std::string>> batch;
  for (const auto& text : texts) {
  std::vector<std::string> tokens;
  std::string input(text);
  if (impl_->family=="madlad") input="<2"+std::string(target)+"> "+input;
  auto status=impl_->tokenizer.Encode(input,&tokens);
  if (!status.ok()) throw std::runtime_error(status.ToString());
  if (impl_->family=="m2m100") tokens.insert(tokens.begin(),"__"+std::string(source)+"__");
  tokens.push_back("</s>");
  if (tokens.size()>512) throw std::runtime_error("Translation group exceeds 512 tokens; split its cues");
  batch.push_back(std::move(tokens));
  }
  if (batch.empty()) return {};
  size_t max_input_tokens=0;
  for (const auto& tokens : batch) max_input_tokens=std::max(max_input_tokens,tokens.size());
  const auto requested_beam=std::getenv("SUBSGEN_TRANSLATION_BEAM");
  const size_t beam_size=std::clamp<size_t>(requested_beam ? std::strtoul(requested_beam,nullptr,10) : 2,1,4);
  ctranslate2::TranslationOptions options;
  options.beam_size=beam_size;
  options.repetition_penalty=1.15f;
  options.no_repeat_ngram_size=3;
  options.max_input_length=512;
  options.max_decoding_length=std::clamp<size_t>(max_input_tokens*3+16,48,512);
  if (beam_size==1) {
    options.callback=[](ctranslate2::GenerationStepResult) {return cancelled.load();};
  }
  std::vector<std::vector<std::string>> prefix(batch.size());
  if (impl_->family=="m2m100") for (auto& p : prefix) p.push_back("__"+std::string(target)+"__");
  auto result=impl_->engine->translate_batch(batch,prefix,options,(batch.size()+impl_->replicas-1)/impl_->replicas);
  if (cancelled.load()) throw std::runtime_error("Cancelled");
  if (result.size()!=batch.size()) throw std::runtime_error("Translation batch size mismatch");
  rust::Vec<rust::String> decoded_batch;
  for (size_t i=0; i<result.size(); ++i) {
  if (result[i].hypotheses.empty()) throw std::runtime_error("Translation produced no result");
  auto output=result[i].hypotheses[0];
  if (impl_->family=="m2m100" && !output.empty() && output.front()==prefix[i][0]) output.erase(output.begin());
  output.erase(std::remove_if(output.begin(),output.end(),[](const std::string& s){return s=="</s>" || s=="<pad>";}),output.end());
  std::string decoded;auto status=impl_->tokenizer.Decode(output,&decoded);
  if (!status.ok()) throw std::runtime_error(status.ToString());
  decoded_batch.push_back(rust::String(decoded));
  }
  return decoded_batch;
}
}
