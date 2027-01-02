# frozen_string_literal: true

require_relative "cop_gem"
require_relative "shared"

# The committed form of an example. tests/fixtures/README.md describes it.
module Fixture
  # Documentation: no cop's behaviour depends on it.
  PROSE = %w[Description StyleGuide Reference References VersionAdded VersionChanged VersionRemoved].freeze

  module_function

  # Another version's.
  def defaults=(defaults)
    @defaults = defaults
    @borrowed = true
  end

  def spec(entry) = "#{entry["spec"]}:#{entry["line"]}"

  # A cop's config in most examples: its defaults, switched on.
  def defaults(cop)
    return @defaults[cop] if @borrowed

    @defaults ||= {}
    @defaults[cop] ||= begin
      config = RuboCop::ConfigLoader.default_configuration.for_cop(cop).to_h
      options = Recording.encode(config.merge("Enabled" => true, "AutoCorrect" => "always")).except(*PROSE)
      options.transform_values { |value| value.is_a?(Array) ? value.map { |item| relocate(item) } : value }
    end
  end

  # A gem's defaults exclude files of the directory that they are loaded in.
  def relocate(item) = item.is_a?(String) ? item.sub(%r{\A#{Regexp.escape(Dir.pwd)}(?=/)}o, "/project") : item

  # What `CopGem.shared` has, as fixtures write it.
  def shared = @shared ||= @borrowed ? @defaults.reject { |name, _| name.include?("/") } : Recording.encode(CopGem.shared)

  def write_shared(dir)
    File.write("#{dir}/shared.json", "#{JSON.pretty_generate(shared)}\n") unless shared.empty?
  end

  def from(entry)
    config = entry["config"].to_h { |name, options| [name, options.is_a?(Hash) ? options.except(*PROSE) : options] }
    cop = entry["cop"]
    fixture = { "spec" => spec(entry), "ruby" => entry["ruby"].to_s }
    fixture["file"] = entry["file"] if entry["file"]
    fixture["prior"] = entry["prior"] if entry["prior"]

    config["AllCops"]&.delete("TargetRubyVersion") if config.dig("AllCops", "TargetRubyVersion").to_s == fixture["ruby"]
    config.delete("AllCops") if config["AllCops"]&.empty?
    CopGem.shared.each_key do |name|
      raise TypeError, "the config has no #{name}" unless config.key?(name)

      config.delete(name) if config[name] == shared[name]
    end
    own = config[cop] || {}
    if (defaults(cop).keys - own.keys).empty?
      config[cop] = own.reject { |key, value| defaults(cop).key?(key) && defaults(cop)[key] == value }
      config.delete(cop) if config[cop].empty?
    else
      fixture["bare"] = true
    end
    fixture["config"] = config unless config.empty?
    fixture.merge("source" => entry["source"])
  end

  # What a runner must rebuild from a fixture.
  def expand(fixture, cop)
    config = fixture.fetch("config", {}).dup
    config = shared.merge(config)
    config[cop] = defaults(cop).merge(config.fetch(cop, {})) unless fixture["bare"]
    config["AllCops"] = { "TargetRubyVersion" => fixture["ruby"].to_f }.merge(config.fetch("AllCops", {}))
    fixture.slice("file", "source", "prior").merge(
      "cop" => cop, "ruby" => fixture["ruby"].to_f, "config" => config
    )
  end

  # One source line, one offense and one option per line, so that a diff reads well.
  def render(cop, examples)
    defaults = defaults(cop).map { |key, value| "#{json(key)}: #{json(value)}" }
    <<~JSON
      {
      "cop": #{json(cop)},
      "rubocop": "#{RuboCop::Version::STRING}",
      "defaults": {
      #{defaults.join(",\n")}
      },
      "examples": [
      #{examples.map { |example| render_example(example) }.join(",\n")}
      ]
      }
    JSON
  end

  LONG = %w[source corrected offenses allows left left_allows].freeze

  def render_example(example)
    head = example.except(*LONG).map { |key, value| "#{json(key)}: #{json(value)}" }.join(", ")
    rest = example.slice(*LONG).map { |key, value| "#{json(key)}: #{list(value)}" }
    "{#{[head, *rest].join(",\n")}}"
  end

  def list(value)
    return json(value) if value.is_a?(Hash) || value.size < 2

    "[\n#{value.map { |item| json(item) }.join(",\n")}]"
  end

  def json(value) = JSON.generate(value)

  # FNV-1a. The runner checks every file against the index, so that an
  # expectation cannot be edited by hand unnoticed.
  def checksum(text)
    sum = text.each_byte.reduce(0xcbf29ce484222325) do |hash, byte|
      ((hash ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    end
    format("%016x", sum)
  end
end
