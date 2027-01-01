# frozen_string_literal: true

require "json"
require_relative "comparison"
require_relative "mutator"

# A cop's recorded examples, and the samples made from them.
class Examples
  FIXTURES = File.expand_path("../../tests/fixtures", __dir__)
  PATH = %r{\A\w[\w.-]*(?:/\w[\w.-]*)*\z}
  RUBY = "3.4"

  def self.native
    ours = Dir[File.expand_path("../../src/cops/*/*.rs", __dir__)].to_set { |path| key(path.split("/").last(2).join("/").delete_suffix(".rs")) }
    Dir.glob("rubocop/*/*.json", base: FIXTURES).map { |path| path.delete_prefix("rubocop/").delete_suffix(".json") }
       .select { |cop| ours.include?(key(cop)) }.sort
  end

  def self.key(name) = name.delete("_").downcase

  def initialize(cop)
    @cop = cop
    files = %w[rubocop ours].map { |set| File.join(FIXTURES, set, "#{cop}.json") }.select { |path| File.exist?(path) }
    recorded = files.flat_map { |path| JSON.parse(File.read(path))["examples"] }
    @examples = recorded.filter_map { |example| sample(example) }
    raise Broken, "#{cop} has no example that parses" if @examples.empty?
  end

  def samples(count, seed)
    random = Random.new(seed + @cop.sum)
    mutator = Mutator.new(random, @examples.map(&:source).uniq, @cop)
    configs = @examples.map(&:config).uniq
    configs += Array.new(configs.size) { merge(*configs.sample(2, random:)) }
    Array.new(count) do
      example = @examples.sample(random:)
      config = random.rand(2).zero? ? example.config : configs.sample(random:)
      Sample.new(mutator.call(example.source), example.file, random.rand(4).zero? ? example.ruby : RUBY, config)
    end
  end

  private

  def sample(example)
    source = Recording.decode_source(example["source"])
    return unless source.valid_encoding? && Mutator.valid?(source)

    # An option that is `nil` in a spec has no value there. On the command line it has its default.
    config = example.fetch("config", {}).transform_values { |options| options.is_a?(Hash) ? options.compact : {} }
    config["AllCops"] = config["AllCops"].except("TargetRubyVersion") if config.key?("AllCops")
    Sample.new(source, example["file"]&.then { |file| file if file.match?(PATH) }, example["ruby"], config.reject { |_, options| options.empty? })
  end

  def merge(first, second = {}) = first.merge(second) { |_, one, other| one.merge(other) }
end
